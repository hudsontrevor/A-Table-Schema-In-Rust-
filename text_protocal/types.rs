use std::{
    fmt::Debug,
    net::{SocketAddr, TcpStream},
};

use crate::text_protocal::request_builder::{BuiltRequest, ParsedRequest, RequestHeaders};

#[derive(Debug, PartialEq)]
pub enum Errors {
    NotBuilt,
    NotParsing,
    InvalidHeaders,
    IncompleteHeaders,
    InvalidHeaderLength,
    SectionPointerOutOfBound,
    InvalidSectionLoadLength,
    InvalidUTF8,
    ClientDisconnected,
    UnknownErr,
    ServerTimeElapsed,
    InvalidPtr,
}

#[allow(unused)]
pub trait EventEmmiterServer<Event: Clone, Errors> {
    fn on(
        &mut self,
        event: Event,
        call: impl for<'a> FnMut(&'a mut TcpStream, &Either, &mut SocketAddr) -> AfterState + 'static,
    ) -> &mut Self;
    fn once(
        &mut self,
        event: Event,
        call: impl for<'a> FnMut(&'a mut TcpStream, &Either, &mut SocketAddr) -> AfterState + 'static,
    ) -> &mut Self;
    fn emit<'a>(
        &mut self,
        event: Event,
        arg: (&'a mut TcpStream, &Either, &mut SocketAddr),
    ) -> bool;
    fn on_with_id(
        &mut self,
        event: Event,
        call: impl for<'a> FnMut(&'a mut TcpStream, &Either, &mut SocketAddr) -> AfterState + 'static,
        id: String,
    ) -> &mut Self;
    fn stop(&mut self, id: &str) -> &mut Self;
    fn delete(&mut self, id: String) -> &mut Self;
    fn on_event(
        &mut self,
        call: impl for<'a> FnMut(Event, &'a mut TcpStream, &Either, &mut SocketAddr) + 'static,
    ) -> &mut Self;
    /// places a listener that will get executed  when a stream gets dropped prematurely cause of a foul request.
    fn on_error(
        &mut self,
        call: impl for<'a> FnMut(Errors, &'a mut TcpStream, &Either, &mut SocketAddr) + 'static,
    ) -> &mut Self;
    fn allow(&mut self, id: &str) -> &mut Self;
    fn an_error<'life_time_a>(
        &mut self,
        err: Errors,
        stream: &'life_time_a mut TcpStream,
        either: &Either,
        socket_addr: &mut SocketAddr,
    ) -> &mut Self;
    fn an_event<'life_time_a>(
        &mut self,
        event: Event,
        stream: &'life_time_a mut TcpStream,
        either: &Either,
        socket_addr: &mut SocketAddr,
    ) -> &mut Self;
}

#[derive(Debug, PartialEq, Clone)]
pub enum Toggle {
    A,
    B,
}
pub type ServerEventListener = (
    Box<dyn for<'a> FnMut(&'a mut TcpStream, &'a Either, &mut SocketAddr) -> AfterState>,
    String,
    Toggle,
    bool,
);

/// These server events must happen per connection.
#[derive(Debug, Clone, Copy, PartialEq, Hash, Eq)]
#[allow(unused)]
pub enum ServerEvents {
    /// event for when a client connects
    Connect,
    /// event for when headers are passed
    HeadersParsed,
    /// event for when sections are parsed from a request.
    SectionsParsed,
    /// event for when a client disconnects.
    /// This is prefferably called when the client disconnected.
    Disconnect,
    /// event for when the server is about to drop a socket after parsing its load.
    /// This event is diffrent from `ServerEvents::Disconnect` as the server allows listeners to decide wether to retain the stream the stream for this event.
    /// For this event continue will
    ToDropSocket,
}

#[derive(Debug, Clone)]
#[allow(unused)]
pub enum Either {
    BuiltRequest(BuiltRequest),
    Headers(RequestHeaders, BuiltRequest),
    HeadersAndSections(ParsedRequest),
    None,
}

#[derive(Debug, PartialEq)]
#[allow(unused)]
pub enum AfterState {
    DropSocket,
    RetainSocket,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ClientEvents {
    Connect,
    HeadersParsed,
    CSectionsParsed,
    /// This is an event called for when a streams single request has been parsed. A state between finished parsing a request and about to drop the connection
    ToDropConnection,
    Disconnect,
}

#[derive(Debug, PartialEq)]
pub enum ClientStates {
    DropConnection,
    RetainConnection,
}
pub trait EventEmmiterClient {
    fn on(
        &mut self,
        event: ClientEvents,
        call: impl FnMut(&mut TcpStream, &mut Either) -> ClientStates + 'static,
    ) -> &mut Self;
    fn once(
        &mut self,
        event: ClientEvents,
        call: impl FnMut(&mut TcpStream, &mut Either) -> ClientStates + 'static,
    ) -> &mut Self;
    fn emit(&mut self, event: ClientEvents, args: (&mut TcpStream, &mut Either)) -> bool;
}
