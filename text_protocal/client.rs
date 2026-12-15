use std::{
    fmt::Debug,
    io::{Error, ErrorKind, Read},
    net::{TcpStream, ToSocketAddrs},
    os::windows::thread,
    thread::sleep,
    time::Duration,
};

use super::{request_builder::*, types::*};
use crate::text_protocal::{
    event_emmiter::ClientEventEmmiter,
    types::{ClientEvents, Either, EventEmmiterClient, EventEmmiterServer},
};

pub struct PClient {
    emmiter: ClientEventEmmiter,
}

const BUFFER_SIZE: usize = 500;
impl PClient {
    pub fn emmiter(&mut self) -> &mut ClientEventEmmiter {
        &mut self.emmiter
    }

    /// appends a listener for when headers are parsed from a stream.
    pub fn on_headers(&mut self, mut call: impl FnMut(&mut TcpStream, &RequestHeaders) + 'static) {
        self.emmiter().on(
            ClientEvents::HeadersParsed,
            move |stream, either| match either {
                Either::Headers(header, _) => {
                    call(stream, header);
                    ClientStates::RetainConnection
                }
                _ => ClientStates::RetainConnection,
            },
        );
    }
    /// Appends a listener for when a headers corresponding sections are parsed
    pub fn on_c_sections(
        &mut self,
        mut call: impl FnMut(&mut TcpStream, &ParsedRequest) + 'static,
    ) {
        self.emmiter().on(
            ClientEvents::CSectionsParsed,
            move |stream, either| match either {
                Either::HeadersAndSections(parsed) => {
                    call(stream, parsed);
                    ClientStates::RetainConnection
                }
                _ => ClientStates::RetainConnection,
            },
        );
    }
    /// appends a listener for when the connection is about to be terminated, when a previously executed listener returned `ClientState::DropConnection` or the server dropped the connection.
    pub fn on_connection_drop(&mut self, mut call: impl FnMut(&mut TcpStream) + 'static) {
        self.emmiter()
            .on(ClientEvents::Disconnect, move |stream, _| {
                call(stream);
                ClientStates::RetainConnection
            });
    }
    /// Appends a listener for when the connection is succesfull,
    pub fn on_connect(&mut self, mut call: impl FnMut(&mut TcpStream) + 'static) {
        self.emmiter().on(ClientEvents::Connect, move |stream, _| {
            call(stream);
            ClientStates::RetainConnection
        });
    }
    /// tries to connect to the addr given.
    pub fn connect(
        mut self,
        addr: &impl ToSocketAddrs,
        number_of_tries: usize,
        header_attr: HeaderAttributes,
        mut on_err: Option<impl FnMut(Error) -> ClientStates>,
    ) {
        let mut on_err = |error| match &mut on_err {
            None => ClientStates::RetainConnection,
            Some(call) => call(error),
        };
        for _ in 0..number_of_tries {
            match TcpStream::connect(addr) {
                Ok(mut stream) => {
                    let mut my_state: Either = Either::None;
                    self.emmiter()
                        .emit(ClientEvents::Connect, (&mut stream, &mut my_state));
                    let mut cache: String = String::new();
                    loop {
                        sleep(Duration::from_millis(20));
                        let mut buffer: [u8; BUFFER_SIZE] = [0; BUFFER_SIZE];
                        match stream.read(&mut buffer) {
                            Ok(0) => {
                                self.emmiter.emit(
                                    ClientEvents::Disconnect,
                                    (&mut stream, &mut Either::None),
                                );
                                break;
                            }
                            Ok(n) => match str::from_utf8(&buffer[..n]) {
                                Err(_) => {
                                    if on_err(ErrorKind::InvalidData.into())
                                        == ClientStates::DropConnection
                                    {
                                        self.emmiter().emit(
                                            ClientEvents::Disconnect,
                                            (&mut stream, &mut my_state),
                                        );
                                        break;
                                    }
                                }
                                Ok(load) => cache += load,
                            },
                            Err(err) => {
                                if on_err(err) == ClientStates::DropConnection {
                                    self.emmiter().emit(
                                        ClientEvents::Disconnect,
                                        (&mut stream, &mut my_state),
                                    );
                                    break;
                                }
                            }
                        };
                        if cache.len() == 0 {
                            continue;
                        }
                        match &my_state {
                            Either::None => {
                                my_state = Either::BuiltRequest(BuiltRequest {
                                    payload: cache.clone(),
                                });
                            }
                            Either::BuiltRequest(built_request) => {
                                match Request::read_headers_stem(
                                    &built_request.payload,
                                    Some(header_attr.clone()),
                                ) {
                                    Ok(header) => {
                                        cache = built_request
                                            .payload
                                            .split_once("\n")
                                            .unwrap()
                                            .1
                                            .to_string();
                                        my_state = Either::Headers(
                                            header,
                                            BuiltRequest {
                                                payload: cache.clone(),
                                            },
                                        );
                                        if !self.emmiter().emit(
                                            ClientEvents::HeadersParsed,
                                            (&mut stream, &mut my_state),
                                        ) {
                                            break;
                                        };
                                    }
                                    Err(_) => {
                                        if on_err(ErrorKind::InvalidData.into())
                                            == ClientStates::DropConnection
                                        {
                                            if !self.emmiter().emit(
                                                ClientEvents::Disconnect,
                                                (&mut stream, &mut my_state),
                                            ) {
                                                break;
                                            };

                                            break;
                                        }
                                    }
                                }
                            }
                            Either::Headers(request_headers, built_request) => {
                                match Request::read_sections_from_raw_descending(
                                    &built_request.payload,
                                    request_headers,
                                ) {
                                    Ok(sections) => {
                                        // for the funct to return ok a fulfilled constraint was that the string supplied had a length equeal or greater than pay_length
                                        cache = cache
                                            .split_at(request_headers.payload_length as usize)
                                            .1
                                            .to_string();
                                        my_state =
                                            Either::HeadersAndSections(ParsedRequest::new_with(
                                                request_headers.clone(),
                                                sections,
                                            ));
                                        if !self.emmiter().emit(
                                            ClientEvents::CSectionsParsed,
                                            (&mut stream, &mut my_state),
                                        ) {
                                            break;
                                        };
                                    }
                                    Err(_) => {
                                        if on_err(ErrorKind::InvalidData.into())
                                            == ClientStates::DropConnection
                                        {
                                            self.emmiter().emit(
                                                ClientEvents::Disconnect,
                                                (&mut stream, &mut my_state),
                                            );
                                            break;
                                        }
                                    }
                                }
                            }
                            Either::HeadersAndSections(_) => {
                                if !self.emmiter().emit(
                                    ClientEvents::ToDropConnection,
                                    (&mut stream, &mut my_state),
                                ) {
                                    break;
                                }
                            }
                        }
                    }
                    break;
                }
                _ => (),
            }
        }
    }
}
