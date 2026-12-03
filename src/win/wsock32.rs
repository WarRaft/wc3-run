//! wsock32 / ws2_32 (by name or wsock32's ordinals): Winsock 1.1 on the
//! host's sockets ([`net`]: BSD's, or Winsock's own on Windows). What
//! differs on BSD is the layout and the words: `sockaddr_in` (no length
//! byte on Windows), `fd_set` (a count and an array, not bits), the errors
//! (`WSAE*`), and `SO_REUSEADDR` (on Windows it shares a port between
//! processes; on BSD that needs `SO_REUSEPORT` too: two clients on one
//! machine share UDP 6112, where LAN games are found).
//!
//! A guest SOCKET is `BASE + n`, a number of ours for a host socket
//! (never given again): the same on every system.

use super::net::{self, Addr, Ready};
use super::*;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Mutex;

const BASE: u32 = 0x1_0000;
const SOCKET_ERROR: u64 = 0xFFFF_FFFF;

thread_local! {
    static LAST: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}
static STARTED: AtomicU32 = AtomicU32::new(0);

fn set_error(e: u32) {
    LAST.set(e);
    set_last_error(e);
}

/// A guest socket: its host socket; how many overlapped operations are
/// pending on it (their host threads) and whether `closesocket` has been
/// called. On Windows closing a socket cancels what's pending on it, each
/// completing with WSA_OPERATION_ABORTED; here a thread blocked in poll
/// isn't woken by a close (macOS), so the threads poll a while at a time
/// and look, and the host socket is closed when the last of them has
/// ended.
struct Sock {
    raw: net::Raw,
    pending: u32,
    closing: bool,
}

static SOCKS: Mutex<Option<HashMap<u32, Sock>>> = Mutex::new(None);
static NEXT: AtomicU32 = AtomicU32::new(BASE);

const WSA_OPERATION_ABORTED: u32 = 995;
const WSAENOTSOCK: u32 = 10038;

fn socks<T>(f: impl FnOnce(&mut HashMap<u32, Sock>) -> T) -> T {
    f(SOCKS.lock().unwrap().get_or_insert_default())
}

/// A host socket made a guest one.
fn add(raw: net::Raw) -> u32 {
    let s = NEXT.fetch_add(1, Ordering::Relaxed);
    socks(|m| m.insert(s, Sock { raw, pending: 0, closing: false }));
    s
}

/// The host socket of a guest one.
fn raw(s: u32) -> Option<net::Raw> {
    socks(|m| m.get(&s).map(|k| k.raw))
}

/// A host call's result: its value, or SOCKET_ERROR and the error set.
fn check<T: TryInto<u64>>(r: std::io::Result<T>) -> u64 {
    match r {
        Ok(v) => {
            set_error(0);
            v.try_into().unwrap_or(0)
        }
        Err(e) => {
            set_error(net::wsa_error(&e));
            log::trace!("socket call failed: {}", LAST.get());
            SOCKET_ERROR
        }
    }
}

/// A call on a guest socket's host socket; WSAENOTSOCK if there's none.
fn on<T: TryInto<u64>>(s: u32, f: impl FnOnce(net::Raw) -> std::io::Result<T>) -> u64 {
    match raw(s) {
        Some(r) => check(f(r)),
        None => {
            set_error(WSAENOTSOCK);
            SOCKET_ERROR
        }
    }
}

fn op_begin(s: u32) {
    socks(|m| {
        if let Some(k) = m.get_mut(&s) {
            k.pending += 1;
        }
    });
}

fn op_end(s: u32) {
    let gone = socks(|m| {
        let k = m.get_mut(&s)?;
        k.pending -= 1;
        (k.pending == 0 && k.closing).then(|| m.remove(&s).unwrap().raw)
    });
    if let Some(r) = gone {
        let _ = net::close(r);
    }
}

fn closing(s: u32) -> bool {
    socks(|m| m.get(&s).is_none_or(|k| k.closing))
}

/// `closesocket`: at once, or (operations pending) shut down, their
/// threads told, closed by the last.
fn close_socket(s: u32) -> u64 {
    let now = socks(|m| match m.get_mut(&s) {
        None => None,
        Some(k) if k.pending > 0 => {
            k.closing = true;
            let _ = net::shutdown(k.raw, 2);
            Some(None)
        }
        Some(_) => Some(Some(m.remove(&s).unwrap().raw)),
    });
    match now {
        None => {
            set_error(WSAENOTSOCK);
            SOCKET_ERROR
        }
        Some(None) => 0,
        Some(Some(r)) => check(net::close(r).map(|_| 0u64)),
    }
}

/// Waits until `s` is ready, a while at a time, while it isn't being
/// closed: false when it is (or the wait fails).
fn wait_ready(s: u32, r: net::Raw, ready: Ready) -> bool {
    loop {
        if closing(s) {
            return false;
        }
        match net::poll(&[(r, ready)], 100) {
            Err(_) => return false,
            Ok(p) if p[0].invalid => return false,
            Ok(p) if p[0].read || p[0].write || p[0].except => return !closing(s),
            Ok(_) => {}
        }
    }
}

/// A guest sockaddr_in (family, port, address in network order).
fn addr_in(at: u32, len: u32) -> Option<Addr> {
    if at == 0 || len < 8 {
        return None;
    }
    let (port, ip) = unsafe { (mem::read_u16(at + 2), mem::read_u32(at + 4)) };
    Some(Addr { ip, port })
}

/// An address to a guest sockaddr_in (16 bytes), its length written.
fn put_addr(a: &Addr, at: u32, len_at: u32) {
    if at == 0 {
        return;
    }
    let mut b = [0u8; 16];
    b[0..2].copy_from_slice(&2u16.to_le_bytes()); // AF_INET
    b[2..4].copy_from_slice(&a.port.to_ne_bytes());
    b[4..8].copy_from_slice(&a.ip.to_ne_bytes());
    let cap = if len_at != 0 { unsafe { mem::read_u32(len_at) } } else { 16 };
    unsafe { mem::write(at, &b[..cap.min(16) as usize]) };
    if len_at != 0 {
        unsafe { mem::write_u32(len_at, 16) };
    }
}

/// SOCK_DGRAM (Windows', SO_TYPE's answer in Windows' numbers).
const SOCK_DGRAM: i32 = 2;
const SOL_SOCKET: i32 = 0xFFFF;
const SO_TYPE: i32 = 0x1008;
const SO_REUSEADDR: i32 = 4;

/// A Windows fd_set (count, then SOCKETs): the sockets in it.
fn fd_set(at: u32) -> Vec<u32> {
    if at == 0 {
        return Vec::new();
    }
    let n = unsafe { mem::read_u32(at) }.min(64);
    (0..n).map(|i| unsafe { mem::read_u32(at + 4 + 4 * i) }).collect()
}

/// The ready ones back into the guest's fd_set.
fn put_fd_set(at: u32, ready: &[u32]) {
    if at == 0 {
        return;
    }
    unsafe {
        mem::write_u32(at, ready.len() as u32);
        for (i, s) in ready.iter().enumerate() {
            mem::write_u32(at + 4 + 4 * i as u32, *s);
        }
    }
}

/// `select` by poll: each socket in the read and write sets waited on for
/// that, the except set's for either (it says what's exceptional).
fn select(rd: u32, wr: u32, ex: u32, ms: i32) -> u64 {
    let sets = [fd_set(rd), fd_set(wr), fd_set(ex)];
    let mut fds = Vec::new();
    let mut whose = Vec::new();
    for (k, set) in sets.iter().enumerate() {
        for &s in set {
            let Some(r) = raw(s) else {
                set_error(WSAENOTSOCK);
                return SOCKET_ERROR;
            };
            fds.push((r, if k == 1 { Ready::Write } else { Ready::Read }));
            whose.push((k, s));
        }
    }
    let polled = match net::poll(&fds, ms) {
        Ok(p) => p,
        Err(e) => {
            set_error(net::wsa_error(&e));
            return SOCKET_ERROR;
        }
    };
    let mut ready: [Vec<u32>; 3] = Default::default();
    for (&(k, s), p) in whose.iter().zip(&polled) {
        if [p.read, p.write, p.except][k] {
            ready[k].push(s);
        }
    }
    put_fd_set(rd, &ready[0]);
    put_fd_set(wr, &ready[1]);
    put_fd_set(ex, &ready[2]);
    set_error(0);
    ready.iter().map(Vec::len).sum::<usize>() as u64
}

/// A hostent in guest memory (one per process, as Winsock's per thread):
/// name, no aliases, AF_INET, 4, the addresses.
fn hostent(name: &str, ips: &[u32]) -> u32 {
    static AT: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    let at = *AT.get_or_init(|| heap::alloc(1024));
    let ips = &ips[..ips.len().min(16)];
    unsafe {
        let names = at + 16;
        put_cstr(names, 256, name);
        let aliases = at + 272;
        mem::write_u32(aliases, 0);
        let list = at + 276;
        let data = list + 4 * 17;
        for (i, ip) in ips.iter().enumerate() {
            mem::write_u32(data + 4 * i as u32, *ip);
            mem::write_u32(list + 4 * i as u32, data + 4 * i as u32);
        }
        mem::write_u32(list + 4 * ips.len() as u32, 0);
        mem::write_u32(at, names);
        mem::write_u32(at + 4, aliases);
        mem::write(at + 8, &2u16.to_le_bytes());
        mem::write(at + 10, &4u16.to_le_bytes());
        mem::write_u32(at + 12, list);
    }
    at
}

/// Guest memory as a slice (the host's call reads or writes it).
fn buf<'a>(at: u32, len: u32) -> &'a mut [u8] {
    unsafe { std::slice::from_raw_parts_mut(at as usize as *mut u8, len as usize) }
}

fn by_ordinal(o: u32) -> Option<&'static str> {
    Some(match o {
        1 => "accept", 2 => "bind", 3 => "closesocket", 4 => "connect", 5 => "getpeername", 6 => "getsockname",
        7 => "getsockopt", 8 => "htonl", 9 => "htons", 10 => "inet_addr", 11 => "inet_ntoa", 12 => "ioctlsocket",
        13 => "listen", 14 => "ntohl", 15 => "ntohs", 16 => "recv", 17 => "recvfrom", 18 => "select", 19 => "send",
        20 => "sendto", 21 => "setsockopt", 22 => "shutdown", 23 => "socket", 51 => "gethostbyaddr",
        52 => "gethostbyname", 57 => "gethostname", 111 => "WSAGetLastError", 112 => "WSASetLastError",
        115 => "WSAStartup", 116 => "WSACleanup", 151 => "__WSAFDIsSet",
        _ => return None,
    })
}

pub fn get(name: &str) -> Imp {
    let name = match name.strip_prefix('#') {
        Some(o) => by_ordinal(o.parse().ok()?)?,
        None => name,
    };
    let (pop, h) = imp(name)?;
    // RUST_LOG=wc3_run::win::wsock32=trace: every call, its arguments,
    // what it gave, the error.
    let n = name.to_string();
    Some((pop, Arc::new(move |c: &mut Call| {
        let r = h(c);
        if log::log_enabled!(log::Level::Trace) && !matches!(n.as_str(), "htons" | "ntohs" | "htonl" | "ntohl" | "__WSAFDIsSet" | "WSAGetLastError") {
            let a: Vec<String> = (0..pop as u32 / 4).map(|i| format!("{:#x}", c.arg(i))).collect();
            log::trace!("{n}({}) = {r:#x} [{}]", a.join(", "), LAST.get());
        }
        r
    })))
}

fn imp(name: &str) -> Imp {
    match name {
        "WSAStartup" => stdcall(2, |c| {
            let d = c.arg(1);
            unsafe {
                mem::write(d, &[0u8; 400]);
                mem::write(d, &0x0202u16.to_le_bytes());
                mem::write(d + 2, &0x0202u16.to_le_bytes());
                mem::write(d + 390, &32767u16.to_le_bytes()); // iMaxSockets
                mem::write(d + 392, &65467u16.to_le_bytes()); // iMaxUdpDg
            }
            put_cstr(d + 4, 257, "wc3-run");
            put_cstr(d + 261, 129, "Running");
            STARTED.fetch_add(1, Ordering::Relaxed);
            0
        }),
        "WSACleanup" => stdcall(0, |_| 0),
        "WSAGetLastError" => stdcall(0, |_| LAST.get() as u64),
        "WSASetLastError" => stdcall(1, |c| {
            set_error(c.arg(0));
            0
        }),
        "htons" | "ntohs" => stdcall(1, |c| (c.arg(0) as u16).swap_bytes() as u64),
        "htonl" | "ntohl" => stdcall(1, |c| c.arg(0).swap_bytes() as u64),
        "inet_addr" => stdcall(1, |c| {
            let s = cstr(c.arg(0));
            match s.trim().parse::<std::net::Ipv4Addr>() {
                Ok(ip) => u32::from_ne_bytes(ip.octets()) as u64,
                Err(_) => 0xFFFF_FFFF, // INADDR_NONE
            }
        }),
        "inet_ntoa" => stdcall(1, |c| {
            let b = c.arg(0).to_ne_bytes();
            static AT: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
            let at = *AT.get_or_init(|| heap::alloc(16));
            put_cstr(at, 16, &format!("{}.{}.{}.{}", b[0], b[1], b[2], b[3]));
            at as u64
        }),
        "gethostname" => stdcall(2, |c| {
            put_cstr(c.arg(0), c.arg(1), &net::host_name());
            0
        }),
        "gethostbyname" => stdcall(1, |c| {
            let n = cstr(c.arg(0));
            let ips: Vec<u32> = if n.is_empty() || n.eq_ignore_ascii_case(&net::host_name()) {
                net::local_addresses()
            } else if let Ok(ip) = n.parse::<std::net::Ipv4Addr>() {
                vec![u32::from_ne_bytes(ip.octets())]
            } else {
                use std::net::ToSocketAddrs;
                (n.as_str(), 0)
                    .to_socket_addrs()
                    .map(|a| a.filter_map(|a| if let std::net::SocketAddr::V4(v) = a { Some(u32::from_ne_bytes(v.ip().octets())) } else { None }).collect())
                    .unwrap_or_default()
            };
            if ips.is_empty() {
                set_error(11001); // WSAHOST_NOT_FOUND
                return 0;
            }
            log::debug!("gethostbyname({n}): {} addresses", ips.len());
            hostent(&n, &ips) as u64
        }),
        "gethostbyaddr" => stdcall(3, |_| {
            set_error(11001);
            0
        }),
        "socket" => stdcall(3, |c| {
            let f = match net::socket(c.arg(0) as i32, c.arg(1) as i32, c.arg(2) as i32) {
                Ok(f) => f,
                Err(e) => {
                    set_error(net::wsa_error(&e));
                    return INVALID;
                }
            };
            // UDP ports shared (more than Windows does unasked): two clients
            // on one machine both on 6112, where LAN games are announced.
            if c.arg(1) == SOCK_DGRAM as u32 {
                let _ = net::set_int(f, SOL_SOCKET, SO_REUSEADDR, 1);
            }
            let s = add(f);
            log::debug!("socket({}, {}) = {s:#x}", c.arg(0), c.arg(1));
            s as u64
        }),
        "closesocket" => stdcall(1, |c| close_socket(c.arg(0))),
        "shutdown" => stdcall(2, |c| on(c.arg(0), |f| net::shutdown(f, c.arg(1) as i32).map(|_| 0u64))),
        "bind" | "connect" => {
            let bind = name == "bind";
            stdcall(3, move |c| {
                let Some(mut a) = addr_in(c.arg(1), c.arg(2)) else {
                    set_error(10014);
                    return SOCKET_ERROR;
                };
                on(c.arg(0), |f| {
                    // WC3RUN_UDP_PORT=6113: this client's UDP 6112 elsewhere, so
                    // a second client on the same machine gets the replies to it
                    // (on one port, a reply goes to one of the two).
                    if bind && u16::from_be(a.port) == 6112 && net::get_int(f, SOL_SOCKET, SO_TYPE).is_ok_and(|t| t == SOCK_DGRAM) {
                        if let Some(p) = std::env::var("WC3RUN_UDP_PORT").ok().and_then(|v| v.parse::<u16>().ok()) {
                            a.port = p.to_be();
                        }
                    }
                    let r = if bind { net::bind(f, &a) } else { net::connect(f, &a) };
                    log::debug!("{} {} = {}", if bind { "bind" } else { "connect" }, a.show(), r.is_ok());
                    r.map(|_| 0u64)
                })
            })
        }
        "listen" => stdcall(2, |c| on(c.arg(0), |f| net::listen(f, c.arg(1) as i32).map(|_| 0u64))),
        "accept" => stdcall(3, |c| {
            let Some(l) = raw(c.arg(0)) else {
                set_error(WSAENOTSOCK);
                return INVALID;
            };
            match net::accept(l) {
                Ok((f, a)) => {
                    put_addr(&a, c.arg(1), c.arg(2));
                    set_error(0);
                    add(f) as u64
                }
                Err(e) => {
                    set_error(net::wsa_error(&e));
                    INVALID
                }
            }
        }),
        "getsockname" | "getpeername" => {
            let peer = name == "getpeername";
            stdcall(3, move |c| {
                on(c.arg(0), |f| {
                    let a = net::name(f, peer)?;
                    put_addr(&a, c.arg(1), c.arg(2));
                    Ok(0u64)
                })
            })
        }
        "send" => stdcall(4, |c| on(c.arg(0), |f| net::send(f, buf(c.arg(1), c.arg(2)), c.arg(3) as i32, None))),
        "recv" => stdcall(4, |c| on(c.arg(0), |f| net::recv(f, buf(c.arg(1), c.arg(2)), c.arg(3) as i32).map(|r| r.0))),
        "sendto" => stdcall(6, |c| {
            let to = addr_in(c.arg(4), c.arg(5));
            if let Some(a) = &to {
                log::trace!("sendto {} {} bytes", a.show(), c.arg(2));
            }
            on(c.arg(0), |f| net::send(f, buf(c.arg(1), c.arg(2)), c.arg(3) as i32, to.as_ref()))
        }),
        "recvfrom" => stdcall(6, |c| {
            // A datagram bigger than the buffer: Windows says WSAEMSGSIZE.
            on(c.arg(0), |f| {
                let (n, a) = net::recv(f, buf(c.arg(1), c.arg(2)), c.arg(3) as i32)?;
                put_addr(&a, c.arg(4), c.arg(5));
                log::trace!("recvfrom {} {n} bytes", a.show());
                Ok(n)
            })
        }),
        "ioctlsocket" => stdcall(3, |c| {
            let (cmd, argp) = (c.arg(1), c.arg(2));
            match cmd {
                // FIONBIO
                0x8004_667E => on(c.arg(0), |f| net::set_nonblocking(f, unsafe { mem::read_u32(argp) } != 0).map(|_| 0u64)),
                // FIONREAD
                0x4004_667F => on(c.arg(0), |f| {
                    let n = net::available(f)?;
                    unsafe { mem::write_u32(argp, n) };
                    Ok(0u64)
                }),
                _ => {
                    log::warn!("ioctlsocket {cmd:#x}");
                    set_error(10045);
                    SOCKET_ERROR
                }
            }
        }),
        "setsockopt" | "getsockopt" => {
            let set = name == "setsockopt";
            stdcall(5, move |c| {
                let (level, opt, val, len) = (c.arg(1) as i32, c.arg(2) as i32, c.arg(3), c.arg(4));
                // Windows' own: SO_UPDATE_ACCEPT_CONTEXT, SO_UPDATE_CONNECT_CONTEXT
                // (an AcceptEx'd or ConnectEx'd socket made like the others),
                // SO_CONDITIONAL_ACCEPT, SO_EXCLUSIVEADDRUSE: nothing to do here.
                if level == SOL_SOCKET && (matches!(opt, 0x700B | 0x7010 | 0x3002) || opt == !4) {
                    set_error(0);
                    return 0;
                }
                on(c.arg(0), |f| {
                    // Windows' SO_DONTLINGER is ~SO_LINGER.
                    if level == SOL_SOCKET && opt == !0x80 {
                        if set {
                            let off = unsafe { mem::read_u32(val) } != 0;
                            net::set_linger(f, !off, 0)?;
                        }
                        return Ok(0u64);
                    }
                    if set {
                        if level == SOL_SOCKET && opt == 0x80 {
                            let (on, secs) = unsafe { (mem::read_u16(val), mem::read_u16(val + 2)) };
                            return net::set_linger(f, on != 0, secs).map(|_| 0);
                        }
                        // A BOOL or an int (Windows may pass fewer bytes).
                        let v: i32 = if len >= 4 { unsafe { mem::read_u32(val) as i32 } } else if len > 0 { unsafe { *(val as usize as *const u8) as i32 } } else { 0 };
                        let r = net::set_int(f, level, opt, v);
                        if let Err(e) = &r {
                            log::debug!("setsockopt({level:#x}, {opt:#x}, {v}): {e}");
                        }
                        r.map(|_| 0)
                    } else {
                        let v = net::get_int(f, level, opt)?;
                        unsafe {
                            mem::write_u32(val, v as u32);
                            mem::write_u32(len, 4);
                        }
                        Ok(0)
                    }
                })
            })
        }
        "select" => stdcall(5, |c| {
            let tv = c.arg(4);
            let ms = if tv != 0 {
                let (sec, usec) = unsafe { (mem::read_u32(tv) as i32, mem::read_u32(tv + 4) as i32) };
                sec.saturating_mul(1000).saturating_add(usec.div_euclid(1000)).max(0)
            } else {
                -1
            };
            select(c.arg(1), c.arg(2), c.arg(3), ms)
        }),
        // (s, code, in, in size, out, out size, returned*, overlapped, routine)
        "WSAIoctl" => stdcall(9, |c| match c.arg(1) {
            // SIO_UDP_CONNRESET: Windows' UDP sockets report an ICMP "port
            // unreachable" as a recvfrom error unless told not to; BSD's
            // (not connected) never do.
            0x9800_000C => {
                if c.arg(6) != 0 {
                    unsafe { mem::write_u32(c.arg(6), 0) };
                }
                0
            }
            code => {
                log::warn!("WSAIoctl {code:#x}");
                set_error(10045);
                SOCKET_ERROR
            }
        }),
        // Overlapped I/O (the game's host: completions on a port). Each
        // operation pending is a host thread doing the blocking call; its
        // end goes to the OVERLAPPED and the socket's port as Windows' does.
        // AcceptEx(listen, accept, buffer, received, local size, remote size, bytes*, overlapped)
        "AcceptEx" => stdcall(8, |c| {
            let (lh, accept, buf, recv_len, local_len, ov) = (c.arg(0), c.arg(1), c.arg(2), c.arg(3), c.arg(4), c.arg(7));
            let Some(l) = raw(lh) else {
                set_error(WSAENOTSOCK);
                return 0;
            };
            op_begin(lh);
            std::thread::spawn(move || {
                // The listening socket may be non-blocking (AcceptEx doesn't
                // care on Windows): wait for a connection, then take it.
                let got = loop {
                    if !wait_ready(lh, l, Ready::Read) {
                        break None;
                    }
                    match net::accept(l) {
                        Err(e) if net::would_block(&e) => {}
                        r => break Some(r),
                    }
                };
                let (f, a) = match got {
                    Some(Ok(x)) if !closing(lh) => x,
                    got => {
                        let e = match got {
                            Some(Err(e)) if !closing(lh) => net::wsa_error(&e),
                            _ => WSA_OPERATION_ABORTED,
                        };
                        log::debug!("AcceptEx on {lh:#x}: error {e}");
                        super::sync::complete(lh, 0, ov, e);
                        op_end(lh);
                        return;
                    }
                };
                // The accepted connection takes the socket the game gave.
                let old = socks(|m| m.get_mut(&accept).map(|k| std::mem::replace(&mut k.raw, f)));
                if let Some(old) = old {
                    let _ = net::close(old);
                }
                let local = net::name(f, false).unwrap_or_default();
                // Our layout (GetAcceptExSockaddrs reads it back): after the
                // received data, the local address, then the remote one.
                put_addr(&local, buf + recv_len, 0);
                put_addr(&a, buf + recv_len + local_len, 0);
                log::debug!("AcceptEx: {} on {accept:#x}", a.show());
                super::sync::complete(lh, 0, ov, 0);
                op_end(lh);
            });
            set_error(997); // ERROR_IO_PENDING
            0
        }),
        // (buffer, received, local size, remote size, local**, local len*, remote**, remote len*)
        "GetAcceptExSockaddrs" => stdcall(8, |c| {
            let (buf, recv_len, local_len) = (c.arg(0), c.arg(1), c.arg(2));
            unsafe {
                mem::write_u32(c.arg(4), buf + recv_len);
                mem::write_u32(c.arg(5), 16);
                mem::write_u32(c.arg(6), buf + recv_len + local_len);
                mem::write_u32(c.arg(7), 16);
            }
            0
        }),
        // (s, WSABUF*, count, bytes*, flags*, overlapped, routine)
        "WSARecv" | "WSASend" => {
            let recv = name == "WSARecv";
            stdcall(7, move |c| {
                let (s, bufs, n, ov) = (c.arg(0), c.arg(1), c.arg(2), c.arg(5));
                let parts: Vec<(u32, u32)> = (0..n).map(|i| unsafe { (mem::read_u32(bufs + 8 * i + 4), mem::read_u32(bufs + 8 * i)) }).collect();
                if recv && c.arg(4) != 0 {
                    unsafe { mem::write_u32(c.arg(4), 0) };
                }
                let io = move || -> (u32, u32) {
                    let Some(f) = raw(s) else { return (0, WSAENOTSOCK) };
                    let mut total = 0u32;
                    for &(p, len) in &parts {
                        // Overlapped I/O doesn't care whether the socket is
                        // non-blocking: wait until it's ready.
                        let r = loop {
                            let r = if recv { net::recv(f, buf(p, len), 0).map(|r| r.0) } else { net::send(f, buf(p, len), 0, None) };
                            match r {
                                Err(e) if net::would_block(&e) && ov != 0 => {
                                    if !wait_ready(s, f, if recv { Ready::Read } else { Ready::Write }) {
                                        break Err(e);
                                    }
                                }
                                r => break r,
                            }
                        };
                        match r {
                            Ok(n) => total += n as u32,
                            Err(e) => return (total, net::wsa_error(&e)),
                        }
                        if recv {
                            break; // one recv's worth, as Windows completes
                        }
                    }
                    (total, 0)
                };
                if ov == 0 {
                    let (b, e) = io();
                    if c.arg(3) != 0 {
                        unsafe { mem::write_u32(c.arg(3), b) };
                    }
                    if e != 0 {
                        set_error(e);
                        return SOCKET_ERROR;
                    }
                    return 0;
                }
                op_begin(s);
                std::thread::spawn(move || {
                    let (b, e) = io();
                    // Closed meanwhile: cancelled, as Windows reports it.
                    let (b, e) = if closing(s) { (0, WSA_OPERATION_ABORTED) } else { (b, e) };
                    log::trace!("{} on {s:#x} done: {b} bytes, error {e}", if recv { "WSARecv" } else { "WSASend" });
                    super::sync::complete(s, b, ov, e);
                    op_end(s);
                });
                set_error(997);
                SOCKET_ERROR
            })
        }
        "__WSAFDIsSet" => stdcall(2, |c| {
            let (s, set) = (c.arg(0), c.arg(1));
            let n = unsafe { mem::read_u32(set) }.min(64);
            (0..n).any(|i| unsafe { mem::read_u32(set + 4 + 4 * i) } == s) as u64
        }),
        _ => None,
    }
}
