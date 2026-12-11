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
pub type ServerEventListener<Events> = (
    Events,
    Box<dyn for<'a> FnMut(&'a mut TcpStream, &'a Either, &mut SocketAddr) -> AfterState>,
    String,
    Toggle,
    bool,
);

/// These server events must happen per connection.
#[derive(Debug, Clone, Copy, PartialEq)]
#[allow(unused)]
pub enum ServerEvents {
    /// event for when a client connects
    Connect,
    /// event for when headers are passed
    HeadersParsed,
    /// event for when sections are parsed from a request.
    SectionsParsed,
    /// event for when a client disconnects.
    Disconnect,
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
    Continue,
}
