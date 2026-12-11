mod text_protocal;

use std::{
    io::Write,
    sync::{LazyLock, Mutex},
};

use crate::text_protocal::{
    request_builder::RequestFactory,
    server::{CarrierSizes, Router, Server},
    types::EventEmmiterServer,
};
use text_protocal::request_builder::{
    BuiltRequest, HeaderAttributes, ParsedRequest, Request, RequestHeaders, Section,
};

#[derive(Debug)]
enum RequestTypes {
    Server,
    POST,
    GET,
}
static REQUEST_FACTORY: LazyLock<RequestFactory> =
    std::sync::LazyLock::new(|| RequestFactory::new(RequestTypes::Server, None));

fn main() {
    let mut server: Server = Server::new(
        "127.0.0.1::8080",
        CarrierSizes {
            max_header_size: 200,
            max_length_per_section: None,
            max_number_of_sections_to_parse: 7,
            max_server_time_in_millis: 50,
            payload_limit: 500,
        },
    );
    server.on_connect(|stream, _| println!("Client Connected {:?}", stream.peer_addr()));
    fn inspect_headers(header: &RequestHeaders) {
        // working hard or hardly working
        for r in 1..100 {}
    }
    server
        .emmiter()
        .on_error(|_err, _stream, _header, _socket| println!("Why would they do this to me "));
    server.on_headers_parsed(|_stream, header, _socket| {
        inspect_headers(header);
    });
    server.on_sections_parsed(|stream, request, socket| {
        println!("Client sent his load, all of it, then sent this request");
        let response = REQUEST_FACTORY.get_request(vec![
            Section(
                "Dear_client".to_string(),
                "This is am example server".to_string(),
            ),
            Section("Sign_off".to_string(), "You beloved server ".to_string()),
        ]);
        let _ = stream.write(&response.build().payload.as_bytes());
    });
    let mut router = Router::new();
    router.route(
        RequestTypes::GET,
        Some("/chumongas".to_string()),
        |stream, request, socket| {
            request.get_sections();
        },
    );
}
