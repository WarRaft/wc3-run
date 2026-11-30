//! wsock32 / ws2_32 (by name or wsock32's ordinals): Winsock started, no
//! sockets yet (the network is down).

use super::*;
use std::sync::atomic::{AtomicU32, Ordering};

static LAST: AtomicU32 = AtomicU32::new(0);
const WSAENETDOWN: u32 = 10050;

fn by_ordinal(o: u32) -> Option<&'static str> {
    Some(match o {
        1 => "accept", 2 => "bind", 3 => "closesocket", 4 => "connect", 5 => "getpeername", 6 => "getsockname",
        7 => "getsockopt", 8 => "htonl", 9 => "htons", 10 => "inet_addr", 11 => "inet_ntoa", 12 => "ioctlsocket",
        13 => "listen", 14 => "ntohl", 15 => "ntohs", 16 => "recv", 17 => "recvfrom", 18 => "select", 19 => "send",
        20 => "sendto", 21 => "setsockopt", 22 => "shutdown", 23 => "socket", 51 => "gethostbyaddr",
        52 => "gethostbyname", 57 => "gethostname", 101 => "WSAAsyncSelect", 111 => "WSAGetLastError",
        112 => "WSASetLastError", 115 => "WSAStartup", 116 => "WSACleanup", 151 => "__WSAFDIsSet",
        _ => return None,
    })
}

fn fail(n: u16) -> Imp {
    stdcall(n, |_| {
        LAST.store(WSAENETDOWN, Ordering::Relaxed);
        INVALID
    })
}

pub fn get(name: &str) -> Imp {
    let name = match name.strip_prefix('#') {
        Some(o) => by_ordinal(o.parse().ok()?)?,
        None => name,
    };
    match name {
        "WSAStartup" => stdcall(2, |c| {
            let d = c.arg(1);
            unsafe {
                mem::write(d, &[0u8; 400]);
                mem::write(d, &0x0202u16.to_le_bytes());
                mem::write(d + 2, &0x0202u16.to_le_bytes());
            }
            put_cstr(d + 4, 257, "wc3-run");
            put_cstr(d + 261, 129, "Running");
            0
        }),
        "WSACleanup" => stdcall(0, |_| 0),
        "WSAGetLastError" => stdcall(0, |_| LAST.load(Ordering::Relaxed) as u64),
        "WSASetLastError" => stdcall(1, |c| {
            LAST.store(c.arg(0), Ordering::Relaxed);
            0
        }),
        "htons" | "ntohs" => stdcall(1, |c| (c.arg(0) as u16).swap_bytes() as u64),
        "htonl" | "ntohl" => stdcall(1, |c| c.arg(0).swap_bytes() as u64),
        "inet_addr" => stdcall(1, |c| {
            let s = cstr(c.arg(0));
            let p: Vec<u8> = s.split('.').filter_map(|x| x.parse().ok()).collect();
            if p.len() == 4 { u32::from_le_bytes([p[0], p[1], p[2], p[3]]) as u64 } else { INVALID }
        }),
        "gethostname" => stdcall(2, |c| {
            put_cstr(c.arg(0), c.arg(1), "localhost");
            0
        }),
        "gethostbyname" | "gethostbyaddr" => stdcall(if name == "gethostbyname" { 1 } else { 3 }, |_| {
            LAST.store(11001, Ordering::Relaxed); // WSAHOST_NOT_FOUND
            0
        }),
        "socket" => fail(3),
        "closesocket" => stdcall(1, |_| 0),
        "bind" | "connect" | "getpeername" | "getsockname" => fail(3),
        "listen" | "shutdown" => fail(2),
        "ioctlsocket" | "WSAAsyncSelect" => fail(if name == "ioctlsocket" { 3 } else { 4 }),
        "getsockopt" => fail(5),
        "setsockopt" => fail(5),
        "recv" | "send" => fail(4),
        "recvfrom" | "sendto" => fail(6),
        "accept" => fail(3),
        "select" => fail(5),
        "__WSAFDIsSet" => stdcall(2, |_| 0),
        "inet_ntoa" => stdcall(1, |c| {
            let b = c.arg(0).to_le_bytes();
            static AT: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
            let at = *AT.get_or_init(|| heap::alloc(16));
            put_cstr(at, 16, &format!("{}.{}.{}.{}", b[0], b[1], b[2], b[3]));
            at as u64
        }),
        _ => None,
    }
}
