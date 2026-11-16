use std::{
    fs::File,
    io::{BufRead, BufReader, Read, Write},
    net::{SocketAddr, TcpListener, TcpStream},
    rc::Rc,
    str::FromStr,
    time::Duration,
};

pub struct EventEmmiter<T: PartialEq, Args> {
    listeners: Vec<(T, fn(Args) -> (), Branch)>,
}
pub trait Emmitions<T: PartialEq, Args> {
    fn on(&mut self, event: T, cal: fn(Args) -> ());
    fn once(&mut self, event: T, cal: fn(Args) -> ());
    fn trigger(&mut self, event: T, args: Args, one_listener: bool) -> bool;
}

impl<T: PartialEq, Args: Clone> Emmitions<T, Args> for EventEmmiter<T, Args> {
    fn on(&mut self, event: T, cal: fn(Args) -> ()) {
        self.listeners.push((event, cal, Branch::A));
    }
    fn once(&mut self, event: T, cal: fn(Args) -> ()) {
        self.listeners.push((event, cal, Branch::B));
    }
    fn trigger(&mut self, event: T, args: Args, one_listener: bool) -> bool {
        let mut index: usize = 0;
        let mut red: Vec<usize> = Vec::new();
        for (event_, call, always) in self.listeners.iter_mut() {
            if *event_ == event {
                (call)(args.clone());
                if *always == Branch::B {
                    red.push(index);
                }
                if one_listener {
                    break;
                }
            }
            index += 1;
        }
        red.iter().for_each(|i| {
            self.listeners.remove(i.to_owned());
        });
        true
    }
}

pub struct Utils;
impl Utils {
    pub fn str_at_junction(str: String, junction: &str) -> Vec<[String; 2]> {
        let contents = str.split(" ").collect::<Vec<&str>>();
        let mut pairs: Vec<[String; 2]> = Vec::new();
        for i in 0..contents.len() - 1 {
            if contents[i] == junction {
                pairs.push([contents[i - 1].to_string(), contents[i + 1].to_string()]);
            }
        }
        return pairs;
    }
    fn strip(string: &String) -> Vec<String> {
        string
            .split(" ")
            .filter(|str| *str != "" && *str != " ")
            .map(|str| str.to_string())
            .collect::<Vec<String>>()
    } // String parsing methods

    pub fn in_both(vec1: &Vec<String>, vec2: &Vec<String>) -> bool {
        for str in vec1.iter() {
            if vec2.contains(str) {
                return true;
            }
        }
        false
    }
}

#[derive(Debug, PartialEq, Clone)]
pub enum RequestTypes {
    Get,
    Post,
    Server,
}

#[derive(Debug, Clone)]
pub struct RequestBuilder {
    pub request: RequestTypes,
    pub tags: Vec<String>,
    pub no_of_sections: u8,
    pub sections: Vec<String>,
    pub payload_length: usize,
}

impl RequestBuilder {
    pub fn default() -> Self {
        Self::make_request(RequestTypes::Get, Vec::new())
    }
    pub fn make_request(request: RequestTypes, tags: Vec<String>) -> RequestBuilder {
        RequestBuilder {
            request,
            tags,
            sections: Vec::new(),
            payload_length: 0,
            no_of_sections: 0,
        }
    }

    pub fn add_section(&mut self, str: String) {
        self.sections.push(str);
        let len = self.sections.len();
        self.no_of_sections = len as u8;
    }
    pub fn build(self) -> String {
        //Since this is in pair with server
        let mut load = String::new();
        for section in self.sections.iter() {
            load += &"Start\n";
            load += section;
            load += &"\nStop\n";
        }
        format!(
            "Request : {:?} ; tags : {} ; sections : {} ;  payload_len : {} ; \n{}",
            self.request,
            self.tags.join(","),
            self.sections.len(),
            if self.sections.len() == 0 {
                0
            } else {
                self.sections
                    .join("")
                    .split("")
                    .collect::<Vec<&str>>()
                    .len()
            },
            load
        )
    }

    ///The method gets request headers for request string supplied
    pub fn parse_headers(string: String) -> Option<RequestBuilder> {
        let mut blant: RequestBuilder = Self::default();
        Utils::str_at_junction(
            string.split("\n").collect::<Vec<&str>>()[0].to_string(),
            ":",
        )
        .into_iter()
        .for_each(|[key, value]| {
            // println!(" Ndo hizi base .{},{}. ", key, value);
            if key == "Request" {
                if value == "Post" {
                    blant.request = RequestTypes::Post
                } else if value == "Get" {
                    blant.request = RequestTypes::Get
                } else {
                    blant.request = RequestTypes::Server
                }
            } else if key == "tags" {
                blant.tags = value
                    .split(",")
                    .map(|str| str.to_string())
                    .collect::<Vec<String>>();
            } else if key == "sections" {
                blant.no_of_sections = u8::from_str(&value.to_string()).unwrap_or(0);
            } else if key == "payload_len" {
                blant.payload_length = usize::from_str(&value.to_string()).unwrap_or(0);
            }
        });
        if blant.request == RequestTypes::Get && blant.tags.len() == 0 {
            return None;
        }
        Some(blant)
    }

    // parses request section from request body supplied
    pub fn parse_sections(string: String) -> Vec<String> {
        let mut sections: Vec<String> = Vec::new();
        let mut have_sec: bool = false;
        string.lines().for_each(|line| {
            let hold = &Utils::strip(&line.to_string());
            if hold.len() == 0 {
                return;
            }
            let hold = &hold[0];
            if hold == "Start" {
                have_sec = true;
                sections.push(String::new());
            } else if hold == "Stop" {
                have_sec = false;
            } else if have_sec {
                let len = sections.len() - 1;
                sections[len] += line
            }
        });
        if have_sec {
            sections.pop();
        }
        return sections;
    }
    pub fn get_all(string: String) -> (Option<RequestBuilder>, Vec<String>) {
        (
            Self::parse_headers(string.clone()),
            Self::parse_sections(string),
        )
    }
}

#[derive(Debug, PartialEq, Clone)]
pub enum Branch {
    A,
    B,
}

pub struct Server {
    pub listener: TcpListener,
    ///Url like resource identifier .
    /// If no tags are set the server will procceed to parse sections from incoming streams. If particular tags are required of clients, initialize those tags and  configure a client verification strategy to filter which streams' sections get proccesed
    pub tags: Vec<String>,
    ///Return false to drop stream before parsing sections
    verify_user: Option<Box<dyn FnMut(RequestBuilder, &Vec<String>) -> bool>>,

    ///Dictates the max number of sections to parse from a request
    /// For this option to be considered set impliment_integrity to true
    max_nummber_of_sections_to_parse: u8,
    initialized: bool,

    /// Dictates the max no of bytes ro be read from a stream
    /// For this option to be considered set impliment_integrity to true
    max_no_of_bytes_per_request: usize,
    /// `Note` : This configuration option only filters out requests that send on overflow of transport options, that is if a request has more sections in its body than the server allows or the request has exceeded the number of bytes that the server allows for one request. All these are considered as configured in the server.
    impliment_integrity: bool,
}

pub enum Respond {
    Raw(String),
    Section(String),
    Sections(Vec<String>),
    Response(RequestBuilder),
    Bytes(Box<[u8]>),
    NoResponse,
}

pub struct Stream {
    stream: TcpStream,
    sockets: SocketAddr,
    no_of_bytes_to_declare_readable: usize,
    // acts as an id but with a hint as when a sockect was created in comparison to another
    at: usize,
}
impl Stream {
    pub fn is_valid(&self) -> bool {
        match self.stream.peek(&mut [0; 2]) {
            Err(_) => false,
            Ok(b) => b > 0,
        }
    }

    pub fn readable(&self) -> bool {
        let mut dummy = [0; 1000];
        match self.stream.peek(&mut dummy) {
            Err(_) => false,
            Ok(no_bytes) => no_bytes >= self.no_of_bytes_to_declare_readable,
        }
    }
    pub fn readable_config(&self, buffer: &mut [u8]) -> bool {
        match self.stream.peek(buffer) {
            Err(_) => false,
            Ok(no) => no > self.no_of_bytes_to_declare_readable,
        }
    }
}

#[derive(Debug, PartialEq, Clone)]
enum Events {
    Connection,
    Message,
    Close,
}

#[derive(Debug, Clone)]
pub struct StreamEvent(Events, fn(&mut TcpStream, &mut SocketAddr) -> ());

pub struct StreamStore {
    store: Vec<Stream>,
    listener: Vec<StreamEvent>,
    no_of_bytes_to_declare_a_stream_readable: usize,
    counter: usize,
}
pub trait StoreMethods {
    // fn purge_event(&mut self, event: Events, with: fn(&mut TcpStream) -> ()) -> ();
    fn broadcast(&mut self, str: String) -> u8;
    fn purge_readable(&mut self, with: fn(&mut TcpStream, &mut SocketAddr)) -> ();
    fn purge(&mut self) -> ();
    fn with_streams(&mut self, with_streams: fn(&mut Vec<Stream>) -> ()) -> ();
}

impl StreamStore {
    fn on(
        &mut self,
        event: Events,
        cal: for<'a, 'b> fn(&'a mut TcpStream, &'b mut SocketAddr) -> (),
    ) {
        self.listener.push(StreamEvent(event, cal));
    }
    ///Triggers a call only  once
    fn trigger<'a>(
        &mut self,
        event: Events,
        args: (&'a mut TcpStream, &'a mut SocketAddr),
    ) -> bool {
        let mut done: bool = false;
        for StreamEvent(event_, call) in self.listener.iter_mut() {
            if *event_ == event {
                (call)(args.0, args.1);
                done = true;
                break;
            }
        }
        done
    }
}

impl StreamStore {
    fn new(no_of_bytes_to_declare_a_stream_readable: usize) -> Self {
        Self {
            store: Vec::new(),
            listener: Vec::new(),
            no_of_bytes_to_declare_a_stream_readable,
            counter: 0,
        }
    }
    fn add_stream(&mut self, mut stream: TcpStream, mut socket: SocketAddr) {
        self.trigger(Events::Connection, (&mut stream, &mut socket));
        self.counter += 1;
        self.store.push(Stream {
            stream,
            no_of_bytes_to_declare_readable: self.no_of_bytes_to_declare_a_stream_readable,
            sockets: socket,
            at: self.counter,
        });
        // self.listener.on();
    }
}

impl StoreMethods for StreamStore {
    fn with_streams(&mut self, with_streams: fn(&mut Vec<Stream>) -> ()) -> () {
        with_streams(&mut self.store)
    }
    fn broadcast(&mut self, str: String) -> u8 {
        for stream in self.store.iter_mut() {
            let _ = stream.stream.write(str.as_bytes());
        }
        self.store.len() as u8
    }
    fn purge_readable(&mut self, with: fn(&mut TcpStream, &mut SocketAddr)) {
        for stream in self.store.iter_mut() {
            if stream.readable() {
                with(&mut stream.stream, &mut stream.sockets);
            }
        }
    }

    ///itterates over the stored streams checking for Close and Message events only. A connection event is only triggered when a stream joins the pool
    fn purge(&mut self) -> () {
        let mut new_listeners = self.listener.clone();
        let mut dead: Vec<usize> = Vec::new();
        let mut i = 0;
        for stream in self.store.iter_mut() {
            if stream.readable() {
                for StreamEvent(event, call) in new_listeners.iter_mut() {
                    if *event == Events::Message {
                        call(&mut stream.stream, &mut stream.sockets);
                        break;
                    }
                }
                // trigger a message listener
            } else if !stream.is_valid() {
                // trigger a close listener
                for StreamEvent(event, call) in new_listeners.iter_mut() {
                    if *event == Events::Close {
                        call(&mut stream.stream, &mut stream.sockets);
                        dead.push(i);
                    }
                }
            }
            i += 1;
        }
        dead.iter().for_each(|j| {
            self.store.remove(*j);
        });
    }
}

impl Clone for Respond {
    fn clone(&self) -> Self {
        match self {
            Self::Raw(arg0) => Self::Raw(arg0.clone()),
            Self::Section(arg0) => Self::Section(arg0.clone()),
            Self::Sections(arg0) => Self::Sections(arg0.clone()),
            Self::Response(arg0) => Self::Response(arg0.clone()),
            Self::NoResponse => Self::NoResponse,
            Respond::Bytes(bytes) => Respond::Bytes(bytes.clone()),
        }
    }
}
impl Server {
    ///Return false to drop stream before parsing sections.This only applies for init_stream_drop.
    pub fn verify_user(
        &mut self,
        verify_user: Box<dyn FnMut(RequestBuilder, &Vec<String>) -> bool>,
    ) {
        self.verify_user = Some(verify_user)
    }
    /// A default server on port `localhost 8080`, no tags initialized, parses max of 2 sections per request and max 1600 bytes per the same wand does not impliment_integrity.
    pub fn default() -> Self {
        Self::new("127.0.0.1:8080", Vec::new(), None, 2, 1600, false)
    }
    pub fn new(
        addr: &str,
        tags: Vec<String>,
        verify_user: Option<Box<dyn FnMut(RequestBuilder, &Vec<String>) -> bool>>,
        max_nummber_of_sections_to_parse: u8,
        max_no_of_bytes_per_request: usize,
        impliment_integrity: bool,
    ) -> Self {
        Self {
            listener: TcpListener::bind(addr).unwrap(),
            tags,
            verify_user,
            max_nummber_of_sections_to_parse,
            initialized: false,
            max_no_of_bytes_per_request,
            impliment_integrity,
        }
    }

    fn read_stream_headers(stream: &mut TcpStream) -> Option<RequestBuilder> {
        let mut info_window_buffer: [u8; 150] = [0; 150];
        stream.peek(&mut info_window_buffer).unwrap();
        RequestBuilder::parse_headers(String::from_utf8_lossy(&info_window_buffer).to_string())
    }
    fn get_sections(
        // &self,
        stream: &mut TcpStream,
        headers: RequestBuilder,
        mut max_payload_per_request: usize,
        max_nummber_of_sections_to_parse: u8,
        impliment_integrity: bool,
    ) -> Result<Vec<String>, Branch> {
        // first of all if its a get read no sections
        if headers.request == RequestTypes::Get {
            return Err(Branch::A);
        }
        let mut buffer: [u8; 800] = [0; 800];
        let mut cache: String = String::new();
        let mut sections: Vec<String>;
        max_payload_per_request = max_payload_per_request / 800;
        loop {
            stream.read(&mut buffer).unwrap();
            cache += &String::from_utf8_lossy(&buffer).to_string();
            sections = RequestBuilder::parse_sections(cache.to_owned());
            if sections.len()
                == if headers.no_of_sections > max_nummber_of_sections_to_parse {
                    max_nummber_of_sections_to_parse
                } else {
                    headers.no_of_sections
                } as usize
                || max_payload_per_request == 0
            {
                break;
            }
            max_payload_per_request -= 1;
            buffer = [0; 800];
        }
        // impliment integrity
        if sections.len() != headers.no_of_sections as usize && impliment_integrity {
            return Err(Branch::B);
        }
        Ok(sections)
        // one might corrupt the no of section to lag server but this maybe a trade of that one might consider for bulk
        // set it configurable
    }

    pub fn init_stream_store(
        mut self,
        no_of_bytes_to_declare_a_stream_readable: usize,
        on_connect: Option<fn(&mut TcpStream, &mut SocketAddr) -> ()>,
        on_readable: Option<fn(&mut TcpStream, &mut SocketAddr) -> ()>,
        on_close: Option<fn(&mut TcpStream, &mut SocketAddr) -> ()>,
        with_stream_store: fn(&mut StreamStore) -> (),
    ) {
        if self.initialized {
            panic!("Server listener was already initialized");
        }
        self.initialized = true;
        let mut stream_store = StreamStore::new(no_of_bytes_to_declare_a_stream_readable);
        if let Some(func) = on_connect {
            stream_store.on(Events::Connection, func);
        }
        if let Some(func) = on_close {
            stream_store.on(Events::Close, func);
        }
        if let Some(func) = on_readable {
            stream_store.on(Events::Message, func);
        }
        // format listeners
        loop {
            with_stream_store(&mut stream_store);
            match self.listener.accept() {
                Err(_) => (),
                Ok((stream, socket)) => {
                    stream_store.add_stream(stream, socket);
                }
            };
            stream_store.purge();
        }
    }

    /// Provides a function that will handle incoming connections that succeed. `Note`: the respond function provided by the closure passed into this function modifies an internal state thus desired responses will only be made at the end of stream processing and only one response can be made.Calling the respond function will result to the later call making changes that will be writen to the stream.
    /// A succesfull connection does not mean that a stream is authenticated  by the server. If a succesfull streams payload is deemed unauthenticated either  by
    /// failure of a request to meet the  transport options as configured in the server ,
    /// a closure for [`Server::verify_user`]
    /// or standard protocal parsing methods , including logic flow of the streams headers , the `Option` passed to the listener will be None and so being  the respond function will have no effect since the strem proccessing will be terminated if so.
    ///
    ///
    pub fn init_stream_drop(
        &mut self,
        mut on: Box<
            dyn FnMut(
                Option<(RequestBuilder, Vec<String>)>,
                &mut dyn FnMut(Respond),
                &SocketAddr,
                usize,
            ),
        >,
    ) {
        self.listener.set_nonblocking(true).unwrap();
        if self.initialized {
            return;
        }
        self.initialized = true;
        let mut count: usize = 0;
        loop {
            match self.listener.accept() {
                Err(ref err) if err.kind() == std::io::ErrorKind::WouldBlock => {
                    std::thread::sleep(Duration::from_millis(50));
                }
                Err(_) => {}
                Ok((mut stream, addr)) => {
                    count += 1;
                    let mut response_: Respond = Respond::NoResponse;
                    let respond: &mut dyn FnMut(Respond) =
                        &mut |response: Respond| response_ = response;
                    stream.set_nonblocking(false).unwrap();
                    let headers = match Self::read_stream_headers(&mut stream) {
                        Some(header) => header,
                        None => {
                            on(None, respond, &addr, count);
                            continue;
                        }
                    };
                    println!(
                        " \n Request {} no : {} ,Headers : {} {} ",
                        "{",
                        count,
                        format!("{:?}", headers)
                            .replace("{", "")
                            .replace("}", "")
                            .replace('"', "")
                            .replace("  ", " ")
                            .replace("RequestBuilder", ""),
                        "}"
                    );

                    if let Some(ref mut verify) = self.verify_user {
                        if !verify(headers.clone(), &self.tags) {
                            println!(" status : unauthorized");
                            on(None, respond, &addr, count);
                            continue;
                        }
                    }
                    match Self::get_sections(
                        &mut stream,
                        headers.clone(),
                        self.max_no_of_bytes_per_request,
                        self.max_nummber_of_sections_to_parse,
                        self.impliment_integrity,
                    ) {
                        Ok(sections) => on(Some((headers, sections)), respond, &addr, count),
                        // Get request dont need to parse sections
                        Err(ref err) if *err == Branch::A => {
                            on(Some((headers, Vec::new())), respond, &addr, count)
                        }
                        Err(_) => {
                            // println!("Failed");
                            // Client exceeded payload limit or client did not uphold integrity. The server interpretes their headers and sections as corrupt if impliment integrity was set to true
                            on(None, respond, &addr, count);
                        }
                    };
                    let mut response_req: RequestBuilder = RequestBuilder::make_request(
                        RequestTypes::Server,
                        vec!["null".to_string()],
                    );
                    match response_ {
                        Respond::Bytes(bytes) => {
                            stream.write(&bytes);
                            continue;
                        }
                        Respond::NoResponse => {
                            continue;
                        }
                        Respond::Raw(raw_str) => {
                            stream.write(raw_str.as_bytes()).unwrap();
                            continue;
                        }
                        Respond::Section(section) => {
                            response_req.add_section(section);
                        }
                        Respond::Sections(items) => {
                            items.into_iter().for_each(|item| {
                                response_req.add_section(item);
                            });
                        }
                        Respond::Response(request_builder) => response_req = request_builder,
                    }
                    stream.write(response_req.build().as_bytes()).unwrap();
                }
            }
        }
    }
}

#[derive(Debug)]
pub struct Listener(
    String,
    fn((RequestBuilder, Vec<String>), &mut dyn FnMut(Respond), &SocketAddr, usize),
    RequestTypes,
);

impl Clone for Listener {
    fn clone(&self) -> Self {
        Listener(self.0.clone(), self.1.clone(), self.2.clone())
    }
}

pub struct Router {
    listeners: Vec<Listener>,
    ///tag evaluation strategy
    /// A request may come in with multiple tags. This guides the router on how to register a  request as for a certain listener .
    tag_eval: for<'a> fn(&'a mut RequestBuilder, &String) -> bool,
}
impl Router {
    pub fn clone_listeners(&self) -> Vec<Listener> {
        self.listeners.clone()
    }
    pub fn on(
        &mut self,
        request_type: RequestTypes,
        event: String,
        call: fn((RequestBuilder, Vec<String>), &mut dyn FnMut(Respond), &SocketAddr, usize),
    ) {
        self.listeners.push(Listener(event, call, request_type));
    }
    ///A function that evaluates which listener will consume a reuests payload. Returning false means no listener will consume the request
    pub fn tag_eval(&mut self, call: for<'a> fn(&'a mut RequestBuilder, &String) -> bool) {
        // this gives us the priviledge to modify the request header that will be passed to a listener
        self.tag_eval = call;
    }
    pub fn new() -> Self {
        Self {
            listeners: Vec::new(),
            tag_eval: |incoming_tags, tag| incoming_tags.tags.contains(tag),
        }
    }

    // lets create another fn for streams that fail
    /// initializes the router binding it to the server provided. If [`one_listener_per_request`] is true only one listener will consume the request event else multiple listeners can act on the incoming request if the are evaluated to do so. See [`Router::tag_eval`].
    /// This function is also a wrapper over the given server.If the server was initialized before being handed to this function, it panicd. See [`Server::init`]
    pub fn init_server(
        self,
        mut server: Server,
        one_listener_per_request: bool,
        on_request_parse_fail: fn(&mut dyn FnMut(Respond), &SocketAddr, usize),
    ) {
        if server.initialized {
            panic!()
        }
        let mut listeners = self.clone_listeners();
        let eval = self.tag_eval.clone();
        server.init_stream_drop(Box::new(
            move |request, respond, addr, counter| match request {
                Some(mut request) => {
                    for Listener(string, call, request_type) in listeners.iter_mut() {
                        if eval(&mut request.0, &string) && &request.0.request == request_type {
                            call(request.clone(), respond, addr, counter);
                            if one_listener_per_request {
                                break;
                            }
                        }
                    }
                }
                None => {
                    on_request_parse_fail(respond, addr, counter);
                }
            },
        ));
    }
}
pub struct Uniq {
    is: [u8; 8],
    chars: [char; 8],
}
impl Uniq {
    pub fn new() -> Self {
        Self {
            is: [0, 0, 0, 0, 0, 0, 0, 0],
            chars: ['A', 'B', 'C', 'D', 'E', 'F', 'G', 'H'],
        }
    }
    pub fn get_uniq(&mut self) -> String {
        let mut uniq: String = String::new();
        self.is.reverse();
        for i in self.is.iter_mut() {
            if *i < 7 {
                *i += 1;
                break;
            } else {
                *i = 0;
            }
        }
        for i in self.is.iter() {
            uniq = self.chars[*i as usize].to_string() + &uniq;
        }
        self.is.reverse();
        uniq
    }
}

struct Lib {
    file: File,
}
impl Lib {
    fn new_r(file_name: &str) -> Option<Self> {
        match File::open(file_name) {
            Err(_) => None,
            Ok(file) => Some(Lib { file }),
        }
    }
    fn new_w(filename: &str) -> Option<Self> {
        match File::create(filename) {
            Err(_) => None,
            Ok(file) => Some(Lib { file }),
        }
    }

    fn sect(&mut self, sect: String) -> Result<usize, std::io::Error> {
        // wait hold up
        let section = format!("SECT;\n {}", sect);
        self.file.write(section.as_bytes())
    }

    fn sects(&mut self, sects: &Vec<String>) -> () {
        for sect in sects {
            let _ = self.sect(sect.clone());
        }
    }

    fn proc(bytes: &[u8]) {
        let window: [u8; 6] = [0; 6];
    }

    fn get_sects(&mut self) -> Vec<&[u8]> {
        let reader = BufReader::new(self.file);
    }
}
