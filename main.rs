use std::ffi::{c_char, c_int, c_short, c_uchar, c_ulong, c_ushort};
use std::mem::{size_of, zeroed};
use std::os::windows::thread;

use crate::text_protocal::request_builder::{HeaderAttributes, Request};

const AF_INET: c_short = 2;
const SOCK_STREAM: c_int = 1;
const IPPROTO: c_int = 6;
const INVALID_SOCKET: usize = usize::MAX;
const SOCKET_ERROR: c_int = -1;

type SOCKET = usize;

#[repr(C)]
struct WSAData {
    w_version: u16,
    w_hig_version: u16,
    i_max_sockets: u16,
    i_max_udp_dg: u16,
    lp_vendor_info: u16,
    sz_description: [u8; 157],
    sz_system_status: [u8; 129],
}

#[repr(C)]
#[derive(Debug, Clone)]
struct InAddr {
    s_addr: c_ulong,
}

#[repr(C)]
struct SockAddrIn {
    sin_family: c_short,
    sin_port: c_ushort,
    sin_addr: InAddr,
    sin_zero: [c_uchar; 8],
}

#[link(name = "ws2_32")]
unsafe extern "system" {
    fn WSAStartup(wVersionRequested: u16, lpWSAData: *mut WSAData) -> c_int;
    fn socket(af: c_int, socket_type: c_int, protocal: c_int) -> SOCKET;
    fn bind(s: SOCKET, name: *const SockAddrIn, name_len: c_int) -> c_int;
    fn listen(s: SOCKET, backlog: c_int) -> c_int;
    fn connect(s: SOCKET, name: *const SockAddrIn, name_len: c_int) -> c_int;
    fn closesocket(s: SOCKET) -> c_int;
    fn WSAGetLastError() -> c_int;
    fn WSACleanup() -> c_int;
    fn accept(s: SOCKET, addr: *mut SockAddrIn, addrlen: *mut c_int) -> SOCKET;
    fn recv(s: SOCKET, buf: *mut c_char, len: c_int, flags: c_int) -> c_int;
    fn send(s: SOCKET, buf: *const c_char, len: c_int, flags: c_int) -> c_int;

}

fn make_socketaddr(ip: [u8; 4], port: u16) -> SockAddrIn {
    SockAddrIn {
        sin_family: AF_INET,
        sin_port: port.to_be(),
        sin_addr: InAddr {
            s_addr: u32::from_ne_bytes(ip),
        },
        sin_zero: [0; 8],
    }
}

// fn main() {
//     unsafe {
//         let mut wsa: WSAData = zeroed();
//         if WSAStartup(0x0202, &mut wsa) != 0 {
//             return;
//         }
//         let server_sock = socket(AF_INET as c_int, SOCK_STREAM, IPPROTO);
//         let addr = make_socketaddr([127, 0, 0, 1], 8080);
//         if server_sock != INVALID_SOCKET {
//             if bind(server_sock, &addr, size_of::<SockAddrIn>() as c_int) == SOCKET_ERROR {
//                 println!("Bind failed {}", WSAGetLastError());
//                 closesocket(server_sock);
//                 WSACleanup();
//             } else {
//                 match listen(server_sock, 128) {
//                     SOCKET_ERROR => {
//                         closesocket(server_sock);
//                         WSACleanup();
//                     }
//                     _ => println!(" server listening ",),
//                 };
//             }
//         }
//         std::thread::spawn(move || {
//             let new_socket = socket(AF_INET as c_int, SOCK_STREAM, IPPROTO);
//             if new_socket != INVALID_SOCKET {
//                 connect(new_socket, &addr, size_of::<SockAddrIn>() as c_int);
//             }
//             loop {
//                 let buffer = "[&[2, 3, 4, 5, 6, 1, 2, 3, 4] ]".as_bytes();
//                 send(new_socket, buffer.as_ptr() as *const c_char, 100, 0);
//             }
//         });

//         loop {
//             let mut client_addr: SockAddrIn = zeroed();
//             let mut len = size_of::<SockAddrIn>() as c_int;
//             let client_socket_handle = accept(server_sock, &mut client_addr, &mut len);
//             if client_socket_handle == INVALID_SOCKET {
//                 println!("Accept syscall failed , {}", WSAGetLastError());
//                 continue;
//             }
//             println!("Client new ");

//             // if i wanted to read from a client
//             let mut recv_buff = [0; 200];
//             recv(client_socket_handle, recv_buff.as_mut_ptr(), 200, 0);

//             let mut str = String::new();
//             for byte in recv_buff.to_vec().iter() {
//                 str += &String::from_utf8_lossy(&[*byte as u8]);
//             }
//             println!("{}", str);
//         }
//     }
// }

fn main() {
    let mut request = Request::to_structure(
        " req : Server_Anointing ; tags : maybe,yu_si,lami ; sec_ptrs : :0  ; pay_length : 5  \n 2       "
            .to_string(),
    );

    #[derive(Debug)]
    enum Cuse {
        Numer,
    }
    let mut p_req = Request::construct("Server");

    println!(
        "{:?} \n {:?} \n {:?} , \n {:?}",
        request.read_headers(HeaderAttributes::small()),
        Request::read_sections_from_raw_descending(
            request
                .ref_if_built()
                .unwrap()
                .payload
                .split_once("\n")
                .unwrap()
                .1,
            &request.read_headers(HeaderAttributes::small()).unwrap()
        ),
        request.parse_load(HeaderAttributes::small()),
        Request::read_headers_stem(&p_req.build().payload, Some(HeaderAttributes::small()))
    );
}
mod text_protocal;
