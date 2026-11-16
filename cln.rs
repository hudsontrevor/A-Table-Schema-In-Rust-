// use std::net::*;
// mod main;
use std::{
    fs::File,
    io::{BufRead, BufReader, Read, Write},
    net::*,
    ops::Add,
    str::FromStr,
};

struct Utils;
impl Utils {
    fn str_at_junction(str: String, junction: &str) -> Vec<[String; 2]> {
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

    fn in_both(vec1: &Vec<String>, vec2: &Vec<String>) -> bool {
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
    request: RequestTypes,
    tags: Vec<String>,
    no_of_sections: u8,
    sections: Vec<String>,
    payload_length: usize,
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
            "Request : {:?} ; tags : {} ; sections : {} ;  payload_len : {:?} ; \n{}",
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
        if !have_sec {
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

fn main() {
    let mut stream = TcpStream::connect("127.0.0.1:8080").unwrap();

    let mut request = RequestBuilder::make_request(
        RequestTypes::Get,
        vec![
            "/GET".to_string(),
            "hfgy35rteugj89576ftysvchgdrti0123fuyhrtgfouplkjni99 ".to_string(),
        ],
    );

    request.add_section("This is a section in my request".to_string());
    request.add_section("This is a section in my request".to_string());
    request.add_section("This is a section in my request".to_string());
    request.add_section("This is a section in my request".to_string());
    request.add_section("This is a section in my request".to_string());
    request.add_section(
        "This is a section in my request hopefully this becomes a section ".to_string(),
    );

    println!("{}", request.clone().build());

    stream.write(request.build().as_bytes());
    // stream.flush().unwrap();

    let mut payload = [0; 3400];
    loop {
        let _ = stream.read(&mut payload);

        println!("payload is : {}", String::from_utf8_lossy(&payload))
    }
}
