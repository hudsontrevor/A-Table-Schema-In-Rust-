//Example implimentation

mod utills;
use std::{
    fs::File,
    io::{Read, Write},
    sync::{LazyLock, Mutex},
};
use utills::{RequestBuilder, RequestTypes, Respond, Router, Server};
const FILEVAR: [&str; 2] = ["/filetran", "/GET"];
static STORE: Mutex<Vec<(String, usize)>> = Mutex::new(Vec::new());
static FILE: LazyLock<File> = std::sync::LazyLock::new(|| File::create("lib.bin").unwrap());

extern crate flate2;
use flate2::{Compress, Compression, Decompress, read::GzDecoder, write::GzEncoder};

fn main() {
    let file_server = Server::new(
        "127.0.0.1:8080",
        vec![FILEVAR[0].to_string(), FILEVAR[1].to_string()],
        // foeard all request to router that
        Some(Box::new(move |inc, mine| {
            inc.tags.len() == 2 && mine.contains(&inc.tags[0])
        })),
        10,
        // 25 mb max
        25_000_000,
        true,
    );

    let mut router: Router = Router::new();
    router.tag_eval(move |incoming_tags, cmp| incoming_tags.tags.contains(cmp));
    router.on(
        RequestTypes::Post,
        FILEVAR[0].to_string(),
        move |(request, sections), respond, socket, count| {
            {
                let store = STORE.lock().unwrap();
                let mut in_: bool = false;
                for (head, _) in store.iter() {
                    if *head == request.tags[1] {
                        in_ = true
                    }
                }
                if store.len() == 4 || in_ {
                    respond(Respond::Section("Full".to_string()));
                    return;
                };
            }
            println!(
                " Post Request : Socket {} , Request no {}",
                socket.ip(),
                count
            );
            let len = sections.len();
            match File::create(
                if request.tags[1]
                    .clone()
                    .split(".")
                    .collect::<Vec<&str>>()
                    .len()
                    < 2
                {
                    request.tags[1].clone() + ".bin"
                } else {
                    request.tags[1].clone()
                },
            ) {
                Err(_) => return,
                Ok(mut file) => {
                    // let mut cmp = GzEncoder::new(file, Compression::best());
                    for section in sections {
                        file.write(section.as_bytes());
                        // let _ = cmp.write(&section.as_bytes());
                    }
                    // let _ = cmp.finish();
                }
            }
            STORE.lock().unwrap().push((request.tags[1].clone(), len));
            respond(Respond::Section("DONE".to_string()))
        },
    );

    router.on(
        RequestTypes::Get,
        FILEVAR[1].to_string(),
        |(request, _), respond, socket, count| {
            let resource = request.tags[1].clone();
            for (head, lib) in STORE.lock().unwrap().iter() {
                println!("Serving lib len : {}", lib);
                if head == &resource {
                    println!("head {}", head);
                    match File::open(head.clone() + ".bin") {
                        Err(_) => respond(Respond::Section("Err.No extensins".to_string())),
                        Ok(mut file) => {
                            let mut comp = [0; 1020];
                            let _ = file.read(&mut comp);
                            respond(Respond::Bytes(Box::new(comp)))
                        }
                    }
                    break;
                }
            }
        },
    );

    println!("Server initialized  ");
    router.init_server(file_server, true, |_, socket, count| {
        println!("Unauthorized client {} request no {}", socket.ip(), count)
    });
}
