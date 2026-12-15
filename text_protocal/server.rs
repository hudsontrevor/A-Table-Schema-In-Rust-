// i want the server once it has authenticated the headers to allow sending of sections indefinately

use crate::text_protocal::{
    event_emmiter::ServerEventEmmiter as EventEmmiter,
    request_builder::{BuiltRequest, HeaderAttributes, ParsedRequest, Request, RequestHeaders},
    types::{AfterState, Either, Errors, EventEmmiterServer, ServerEvents},
};
use std::str;
use std::{
    collections::HashMap,
    fmt::Debug,
    io::{ErrorKind, Read},
    net::{SocketAddr, TcpListener, TcpStream},
    sync::mpsc,
    thread,
    time::Duration,
};

/// minimum number of bytes that a succsesfull header can have.
const MIN_HEADER_LENGTH: usize = 60;
const HEADER_BUFFER_SIZE: usize = 500;
const MIN_NO_OF_CYCLES_FOR_A_STREAM: usize = 4;
/// allows config of sizes required by the server.
#[allow(unused)]
#[derive(Debug, Clone, Copy)]
pub struct CarrierSizes {
    /// in bytes
    pub max_header_size: usize,
    pub max_number_of_sections_to_parse: usize,
    /// in bytes
    pub payload_limit: usize,
    // i ask myself whether it should be here
    /// its an optional parameter for constraiting the sections length.
    pub max_length_per_section: Option<usize>,
    /// Some requests might delay on sending data. This configures how many server cycles a request should live for. The server attempts to jump a streams request from one state to another in a cycle, itterating through stored streams.
    /// The server will :
    ///     * check if a stream is readable and try proccessing its headers if so, which , if succesfull, will emit a `ServerEvent::HeadersParsed` event for that stream in that cycle. from `Either::None` -> `Either::BuiltRequest(_)` | may pause and continue in the next cycle if headers sent are not complete | -> `Either::Headers(_)`
    ///     * on the next cycle try to parse a streams sections if it was not dropped by a listener and emit a `ServerEvents::SectionsParsed` event. `Either::Headers(_)` -> `Either::HeadersAndSections(_)`
    ///     * to to drop the stream, if not listener returns a `AfterState::DropSocket` the stream will get dropped. `
    ///
    /// The minimum number of cycles to process a streams payload is ` MIN_NO_OF_CYCLES_FOR_A_STREAM = 4 `. If a value below this is given the server will default to `MIN_NO_OF_CYCLES_FOR_A_STREAM = 4 `.
    /// If a stream has reched the end of its life time, cycles_left = 0 , the server will drop it automatically.
    pub max_server_cycles: usize,
}

/// An implimentation server for the protocal.
/// The server impliments an enabled listener pool, that is the listeners are granted the ability to affect the flow of request proccesing based on what they say, the enum variant they return.
/// However, the majority does not win. The enum `AfterState` exposes only two variants. When a listener returns the variant `AfterState::RetainSocket`it is taken lightly that it has no disregards to the continuation of request proccessing but `AfterState::DropSocket` signalls the server to drop the socket when an event was emmited and at least one listener returns this variant.
/// This applies to all events emmited by the server except   `ServerEvents::Disconnect`, only when a listener returns `AfterState::DropSocket` for a particular stream about to be dropped, by event `ServerEvents::ToDropSocket` will the stream get dropped if no listener returns this variant the stream persists untill its life time ends , `but` at this stage the server has read the headers and sections from a streams payload, management of streams beyond this point should be done manually by use of listeners for the event `ServerEvents::ToDropSocket` for the allowed server time .
/// For the event `ServerEvents::Disconnect` what listeners may plea of this event is discarded, the stream gets automatically dropped regardless of whichever variant a listener returned. The event is only configured server to notify the listeners that a stream/client is to be or has disconnected. This event ,as implimented, is paired with an error emittion of a client disconnect.
/// For the Event `ServerEvents::ToDropSocket` the server will not drop the stream unless a listener returns `AfterState::DropSocket`, this is how the `auto_drop_socket` option in the server is implimented.
/// If `auto_drop_sockets` is set to false no listener will be placed by the server to drop these streams and they will remain in the pool, unless a custom listener does this, streams at this stage will be handled by listeners waiting for the event `ServerEvents::ToDropSocket` as they are stuck at this stage, mataphorically, with no one telling them to leave.
/// This is as configured in the server.
/// `In Summary `Take of it as, if one or more listeners go against the progression of stream processing their pleas will be heard and the stream will get dropped for most events .
/// `NOTE` : The above ability of listeners can only be implimented by getting the event emmiter and placing listeners directly, manualy configuring the return type and the server promises to hear your listener's plea, except for the above stated Event.
/// Methods in this object with prafix `on` do place listeners but are set to not affect flow of stream proccessing, they all return `AfterState::RetainSocket`.
/// The server emits various events at stages of payload, but importantly headers are parsed first before sections.
#[allow(unused)]
pub struct Server {
    listener_bind_to: String,
    emmiter: EventEmmiter,
    /// a tuple to house the `on_readable` listener and the `on_read` listener
    when_read: (
        Option<Box<dyn for<'a> FnMut(&'a mut TcpStream, &[u8])>>,
        Option<Box<dyn for<'a> FnMut(&'a mut TcpStream, &[u8])>>,
    ),
    sizes: CarrierSizes,
    /// wther to drop TcpStreams when their payload(headers and sectiona) are done being parsed.
    /// If set to true `ServerEvents::ToDropSocket` will only get executed once for a streams lifetime in the server, otherwise, the variant will get emitted many times untill a listener says it should be dropped or the stream runs out of server cycles.
    auto_drop_sockets: bool,
}
#[allow(unused)]
impl Server {
    pub fn new(addr: &str, carrier_sizes: CarrierSizes, auto_drop_sockets: bool) -> Self {
        Self {
            listener_bind_to: addr.to_string(),
            emmiter: EventEmmiter::new(),
            when_read: (None, None),
            sizes: carrier_sizes,
            auto_drop_sockets,
        }
    }
    /// gives a mutable refrence to the underlying event emmiter.
    /// with is it gives one the option to drop sockets mid procces by manually configuring the listener.
    pub fn emmiter(&mut self) -> &mut EventEmmiter {
        &mut self.emmiter
    }

    /// appends a listener for when a client connects
    pub fn on_connect(
        &mut self,
        mut call: impl for<'a> FnMut(&'a mut TcpStream, &mut SocketAddr) + 'static,
    ) {
        self.emmiter()
            .on(ServerEvents::Connect, move |stream, _, addr| {
                call(stream, addr);
                AfterState::RetainSocket
            });
    }
    /// a listener to when a stream becomes first reaable, when a significant number of bytes are first read from a stream.
    pub fn on_readable(&mut self, call: impl for<'a> FnMut(&'a mut TcpStream, &[u8]) + 'static) {
        self.when_read.0 = Some(Box::new(call));
    }
    /// a listener to when bytes are read from a stream except for the first time.
    pub fn on_read(&mut self, call: impl for<'a> FnMut(&'a mut TcpStream, &[u8]) + 'static) {
        self.when_read.1 = Some(Box::new(call));
    }

    /// appends a listener for when headers are parsed from a streams/clients payload
    pub fn on_headers_parsed(
        &mut self,
        mut call: impl for<'a> FnMut(&'a mut TcpStream, &RequestHeaders, &mut SocketAddr) + 'static,
    ) -> () {
        self.emmiter()
            .on(ServerEvents::HeadersParsed, move |stream, either, addr| {
                if let Either::Headers(header, _) = either {
                    call(stream, header, addr)
                };
                AfterState::RetainSocket
            });
    }

    /// appends a listener for when sections are pased from a streams payload
    pub fn on_sections_parsed(
        &mut self,
        mut call: impl for<'a> FnMut(&'a mut TcpStream, &ParsedRequest, &mut SocketAddr) + 'static,
    ) {
        self.emmiter()
            .on(ServerEvents::SectionsParsed, move |stream, either, addr| {
                if let Either::HeadersAndSections(parse_request) = either {
                    call(stream, parse_request, addr)
                };
                AfterState::RetainSocket
            });
    }
    /// appends a listener when a stream disconnects
    pub fn on_diconnect(
        &mut self,
        mut call: impl for<'a> FnMut(&'a mut TcpStream, &mut SocketAddr) + 'static,
    ) {
        self.emmiter()
            .on(ServerEvents::Disconnect, move |stream, either, addr| {
                if let Either::None = either {
                    call(stream, addr)
                };
                AfterState::RetainSocket
            });
    }

    fn check_if_readable(stream: &TcpStream, try_again: bool) -> bool {
        match stream.peek(&mut [0; MIN_HEADER_LENGTH]) {
            Ok(n) => {
                if n == 60 {
                    true
                } else {
                    false
                }
            }
            Err(ref err) if err.kind() == std::io::ErrorKind::Interrupted && try_again => {
                Self::check_if_readable(stream, false)
            }

            _ => false,
        }
    }

    /// it only returns none when we ar sure a client has dropped else a string
    fn poll_client<'poll>(&mut self, stream: &mut TcpStream, is_first: bool) -> Option<String> {
        let mut gotten = String::new();
        loop {
            let mut try_buffer: [u8; HEADER_BUFFER_SIZE] = [0; HEADER_BUFFER_SIZE];
            match stream.read(&mut try_buffer) {
                Ok(number) => {
                    if number == 0 {
                        return None;
                    }
                    if is_first {
                        self.read_first(stream, &mut try_buffer[..number]);
                    } else {
                        self.read(stream, &mut try_buffer[..number]);
                    }
                    match str::from_utf8_mut(&mut try_buffer[..number]) {
                        Err(_) => {
                            stream.shutdown(std::net::Shutdown::Both);
                            return None;
                        }
                        Ok(str) => gotten += str,
                    }
                }
                Err(ref err) if err.kind() == ErrorKind::WouldBlock => {
                    return Some(gotten);
                }
                Err(ref err) if err.kind() == ErrorKind::Interrupted => {
                    continue;
                }
                Err(err) => {
                    return None;
                }
            }
        }
    }

    fn read_first(&mut self, stream: &mut TcpStream, bytes_read: &[u8]) {
        if let Some(call) = &mut self.when_read.0 {
            call(stream, bytes_read)
        }
    }

    /// Declares that a stream has been read from and provides
    fn read(&mut self, stream: &mut TcpStream, bytes_read: &[u8]) {
        if let Some(call) = &mut self.when_read.1 {
            call(stream, bytes_read)
        }
    }

    fn try_jump_from_built_request(
        &mut self,
        stream: &mut TcpStream,
        socket: &mut SocketAddr,
        either: &mut Either,
        header_size: HeaderAttributes,
        // assumes this is the whole load
        load: BuiltRequest,
    ) -> bool {
        let split = load.payload.split_once("\n");
        if !split.is_some() {
            return false;
        }
        let (header, other) = split.unwrap();
        match Request::read_headers_stem(header, Some(header_size)) {
            Ok(headers) => {
                *either = Either::Headers(
                    headers.clone(),
                    BuiltRequest {
                        payload: other.to_string(),
                    },
                );
                self.emmiter()
                    .emit(ServerEvents::HeadersParsed, (stream, either, socket))
            }
            Err(err) => {
                self.emmiter()
                    .an_error(err, stream, either, socket)
                    .emit(ServerEvents::Disconnect, (stream, either, socket));
                false
            }
        }
    }

    /// retursn a boolean indicating wether to reatain the stream or not
    fn handle_on_connect(
        &mut self,
        stream: &mut TcpStream,
        socket: &mut SocketAddr,
        either: &mut Either,
        how_many_try_again: usize,
        header_size: HeaderAttributes,
    ) -> bool {
        let mut try_buffer: [u8; HEADER_BUFFER_SIZE] = [0; HEADER_BUFFER_SIZE];
        match stream.read(&mut try_buffer) {
            Ok(0) => {
                self.emmiter()
                    .an_error(Errors::ClientDisconnected, stream, either, socket)
                    .emit(ServerEvents::Disconnect, (stream, either, socket));
                false
            }
            Ok(v) => {
                match either {
                    Either::None => {
                        self.read_first(stream, &try_buffer[..v]);
                        *either = Either::BuiltRequest(BuiltRequest {
                            payload: String::from_utf8_lossy(&try_buffer[..v]).to_string(),
                        });
                    }
                    Either::BuiltRequest(req) => {
                        self.read(stream, &try_buffer[..v]);
                        *either = Either::BuiltRequest(BuiltRequest {
                            payload: String::from_utf8_lossy(&try_buffer[..v]).to_string()
                                + &req.payload,
                        });
                    }
                    _ => (),
                };
                // if weve reached the number of times we are to try again we try to parse headers
                if how_many_try_again == 0 {
                    if let Either::BuiltRequest(load) = &either {
                        self.try_jump_from_built_request(
                            stream,
                            socket,
                            either,
                            header_size,
                            load.clone(),
                        )
                    } else {
                        self.emmiter()
                            .an_error(Errors::ServerTimeElapsed, stream, either, socket)
                            .emit(ServerEvents::Disconnect, (stream, either, socket));
                        false
                    }
                } else {
                    self.handle_on_connect(
                        stream,
                        socket,
                        either,
                        how_many_try_again - 1,
                        header_size,
                    )
                }
            }
            Err(ref err) if err.kind() == ErrorKind::Interrupted && how_many_try_again > 0 => {
                self.handle_on_connect(stream, socket, either, how_many_try_again - 1, header_size)
            }
            Err(ref err) if err.kind() == ErrorKind::WouldBlock => true,
            Err(err) => {
                self.emmiter()
                    .an_error(Errors::UnknownErr, stream, either, socket)
                    .emit(ServerEvents::Disconnect, (stream, either, socket));
                false
            }
        }
    }

    /// The router provided will only use one listener in the server under the id : `ROUTER`. That means the router can be managed by emmiter methods by its id . See EventEmmiter management methods.
    /// The closure `after_cycle` gets called after every server cycle.
    /// server cycles can be 1000ms or 5ms apart as those are the durations the server waits for a stream when there are no streams present in its pool and when  there are.
    pub fn build(
        mut self,
        router: Option<Router>,
        mut after_cycle: Option<
            Box<
                dyn for<'a> FnMut(
                    &'a mut Vec<(TcpStream, Either, SocketAddr, usize)>,
                    &'a mut EventEmmiter,
                ),
            >,
        >,
    ) {
        // we get an mpc
        let tcp_listener = TcpListener::bind(self.listener_bind_to.clone()).unwrap();
        let (sender, reciever) = mpsc::channel::<(TcpStream, SocketAddr)>();
        let limit = self.sizes.payload_limit;
        let sect_limit = self.sizes.max_length_per_section;

        self.emmiter().on(
            ServerEvents::HeadersParsed,
            move |_, either, _| match either {
                Either::Headers(headers, _) => {
                    if headers.payload_length as usize >= limit && {
                        match (
                            sect_limit,
                            Request::sort_section_pointers(&headers.sction_pointers),
                        ) {
                            (Some(sect_limit), Some(sct_ptrs)) => {
                                let mut last: Option<usize> = None;
                                let mut i = 0;
                                'my_loop: loop {
                                    let (_, ptr) = sct_ptrs[i];
                                    if last.is_none() {
                                        if limit - sct_ptrs[0].1 > sect_limit {
                                            break 'my_loop false;
                                        }
                                    } else if last.as_ref().unwrap() - ptr > sect_limit {
                                        break 'my_loop false;
                                    }
                                    last = Some(ptr);
                                    if i == sct_ptrs.len() - 1 {
                                        break 'my_loop true;
                                    }
                                    i += 1;
                                }
                            }
                            (Some(_), None) => false,
                            (None, _) => true,
                        }
                    } {
                        AfterState::RetainSocket
                    } else {
                        AfterState::DropSocket
                    }
                }
                // we explicitly gave a headers parsed if any other variant is provided for this socket drop it. but this is likely
                _ => AfterState::DropSocket,
            },
        );

        if let Some(router) = router {
            let mut map = router.build_table();
            self.emmiter().on_with_id(
                ServerEvents::SectionsParsed,
                move |stream, either, socket: &mut SocketAddr| match either {
                    Either::HeadersAndSections(parsed) => {
                        match map.get_mut(&parsed.get_header().request_type) {
                            Some(call) => call(stream, parsed, socket),
                            None => AfterState::RetainSocket,
                        }
                    }
                    _ => AfterState::RetainSocket,
                },
                "ROUTER".to_string(),
            );
        };
        if self.auto_drop_sockets {
            self.emmiter()
                .on(ServerEvents::ToDropSocket, |_, _, _| AfterState::DropSocket);
        }
        thread::spawn(move || {
            loop {
                if let Ok(bundle) = tcp_listener.accept() {
                    if sender.send(bundle).is_err() {
                        break;
                    };
                }
            }
        });
        let mut pool: Vec<(TcpStream, Either, SocketAddr, usize)> = Vec::new();
        let const_header_size = HeaderAttributes::knock_youself_out(
            self.sizes.max_header_size,
            self.sizes.max_number_of_sections_to_parse,
        );
        loop {
            let mut wait: u64 = if pool.len() == 0 { 1000 } else { 5 };
            match reciever.recv_timeout(Duration::from_millis(wait)) {
                Ok((mut stream, mut socket)) => {
                    if self.emmiter().emit(
                        ServerEvents::Connect,
                        (&mut stream, &Either::None, &mut socket),
                    ) {
                        pool.push((
                            stream,
                            Either::None,
                            socket,
                            if MIN_NO_OF_CYCLES_FOR_A_STREAM > self.sizes.max_server_cycles {
                                MIN_NO_OF_CYCLES_FOR_A_STREAM
                            } else {
                                self.sizes.max_server_cycles
                            },
                        ));
                    };
                }
                _ => (),
            };
            let mut reds: Vec<usize> = Vec::new();
            let mut check_time = |time_left: &mut usize, i: usize| {
                if *time_left == 0 {
                    reds.push(i);
                } else {
                    *time_left -= 1 as usize
                }
            };
            let mut i: usize = 0;
            let max_header_load = self.sizes.max_header_size;
            for (stream, either, socket, max_server_time_allowed) in pool.iter_mut() {
                // we try to progress parsing for whicever state the stream is in
                match either {
                    Either::None => {
                        if !self.handle_on_connect(
                            stream,
                            socket,
                            either,
                            max_header_load / HEADER_BUFFER_SIZE,
                            const_header_size.clone(),
                        ) {
                            *max_server_time_allowed = 0;
                        }
                        check_time(max_server_time_allowed, i);
                    }
                    Either::BuiltRequest(_) => {
                        if !self.handle_on_connect(
                            stream,
                            socket,
                            either,
                            max_header_load / HEADER_BUFFER_SIZE,
                            const_header_size.clone(),
                        ) {
                            *max_server_time_allowed = 0;
                        }
                        check_time(max_server_time_allowed, i);
                    }
                    Either::Headers(request_headers, built_request) => {
                        // we need to try to get as many bytes of the stream as we can
                        let load_len = request_headers.payload_length as usize;
                        let load_gotten = self.poll_client(stream, false);
                        // remove client from pool if disconnected
                        if load_gotten.as_ref().is_some() {
                            let assembled_load =
                                built_request.payload.to_string() + &load_gotten.unwrap();
                            if assembled_load.len() < load_len {
                                check_time(max_server_time_allowed, i);
                                continue;
                            }
                            *either = Either::HeadersAndSections(ParsedRequest::new_with(
                                request_headers.clone(),
                                Request::read_sections_from_raw_descending(
                                    &assembled_load,
                                    &request_headers,
                                )
                                .unwrap_or(Vec::new()),
                            ));
                            if !self
                                .emmiter()
                                .emit(ServerEvents::SectionsParsed, (stream, either, socket))
                            {
                                *max_server_time_allowed = 0;
                            }
                        } else {
                            // a none signalls diconnested client
                            self.emmiter()
                                .an_error(Errors::InvalidUTF8, stream, either, socket)
                                .emit(ServerEvents::Disconnect, (stream, either, socket));
                            *max_server_time_allowed = 0;
                        }
                        check_time(max_server_time_allowed, i);
                    }
                    Either::HeadersAndSections(_) => {
                        if !self
                            .emmiter()
                            .emit(ServerEvents::ToDropSocket, (stream, either, socket))
                        {
                            // times up ni***
                            *max_server_time_allowed = 0;
                        }
                        check_time(max_server_time_allowed, i);
                    }
                }
                i += 1;
            }
            reds.reverse();
            for idx in reds {
                let _ = pool.remove(idx);
            }
            if let Some(call) = &mut after_cycle {
                call(&mut pool, self.emmiter())
            };
        }
    }
}
#[allow(unused)]
type Listener = dyn for<'a> FnMut(&'a mut TcpStream, &ParsedRequest, &mut SocketAddr) + 'static;

/// A struct that aids for configuration of routes in the server.
/// The router only taps in once headers and sections are parsed, if earlier action is required `dont` use this.
/// The `Router` allows one to configure routes for request types and add constraint of tags required in a request for a specific route .
/// If more that one tag is required of a route, try to split the load to several routes under the same request_type, that is one tag per route, as a route will only be executed if that tag is present in the requests tag pool  .
/// `Simply` : ... there is no simpler way i can describe that. Maybe this can help.
///
/// ```
/// // the router
/// let mut router = Router::new() ;
///
/// fn save_file ( sections : &Vec<Sections>) {
///  // working hard ... or hardly working    
///  }
/// // sample
/// router.route(
/// 'POST',
/// Some('file'.to_string()) ,
///   |_tcp_stream , parsed_request , _socket | {
///     // never None at this point
///     save_file(parsed_request.get_sections().as_ref().unwrap())
/// }
/// )
///
/// // if  the addition of a second tag was to perform another task. Add it as a seperate listener under the same request_type both will be executed if a request has both ... why was that so hard to say earlier.
/// router.route(
/// 'POST',
/// Some('debug'.to_string()) ,  |tcp_stream , parsed_request , _socket | {
///  // aaahhh we dubugin somethin
///  tcp_stream.write("we both know you're larping".as_bytes())
/// })
///
/// // If a route is configured to have no tag constraint it will always run for that request_type.
/// router.route(
/// 'POST',
/// None,  |tcp_stream , parsed_request , _socket | {
/// println!("They posting smn ");
/// })
///
/// // if the confirmation of both tags is still required for a request just put a route for a tag and check inside the route if the other exists
///
///
#[allow(unused)]
pub struct Router {
    routes: Vec<(String, Box<Listener>, Option<String>)>,
}
#[allow(unused)]
impl Router {
    /// will route incoming traffic under the specified request type to this listener. If tag_required is set to Some(value) then the constraint of the incoming request having that tag in its tag pool will be added for this call to be executed.
    /// The method `ParsedRequest::get_sections()` will always return Some(value) never None.
    pub fn route(
        &mut self,
        request_type: impl Debug,
        tag_required: Option<String>,
        call: impl for<'a> FnMut(&'a mut TcpStream, &ParsedRequest, &mut SocketAddr) + 'static,
    ) {
        self.routes
            .push((format!("{:?}", request_type), Box::new(call), tag_required));
    }

    pub fn new() -> Self {
        Router { routes: Vec::new() }
    }
    pub fn build_table(
        self,
    ) -> HashMap<
        String,
        Box<dyn for<'a> FnMut(&'a mut TcpStream, &ParsedRequest, &mut SocketAddr) -> AfterState>,
    > {
        let mut bundles: Vec<(
            String,
            Vec<(
                Option<String>,
                Box<dyn for<'a> FnMut(&'a mut TcpStream, &ParsedRequest, &mut SocketAddr)>,
            )>,
        )> = Vec::new();
        for (request_type, mut call, tag) in self.routes {
            if let Some((r_type, pool)) = bundles.iter_mut().find(|(r, _)| *r == request_type) {
                pool.push((tag, call));
            } else {
                bundles.push((request_type, vec![(tag, call)]));
            }
        }
        let mut table: HashMap<
            String,
            Box<
                dyn for<'a> FnMut(&'a mut TcpStream, &ParsedRequest, &mut SocketAddr) -> AfterState,
            >,
        > = HashMap::new();
        for (request_type, mut pool) in bundles {
            table.insert(
                request_type,
                Box::new(move |stream, request, socket| {
                    for (tag, call) in pool.iter_mut() {
                        match tag {
                            None => call(stream, request, socket),
                            Some(required_tag) => {
                                if request.get_header().tags.contains(required_tag) {
                                    call(stream, request, socket)
                                }
                            }
                        }
                    }
                    AfterState::RetainSocket
                }),
            );
        }
        table
    }
}
