//! wsock32 / ws2_32 (by name or wsock32's ordinals): Winsock 1.1 on the
//! host's sockets (POSIX). What differs is the layout and the words:
//! `sockaddr_in` (no length byte on Windows), `fd_set` (a count and an
//! array, not bits), the errors (`WSAE*`), and `SO_REUSEADDR` (on Windows
//! it shares a port between processes; on BSD that needs `SO_REUSEPORT`
//! too: two clients on one machine share UDP 6112, where LAN games are
//! found).
//!
//! A guest SOCKET is `BASE + fd`.

use super::*;
use std::sync::atomic::{AtomicU32, Ordering};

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

/// The WSA error of the host's errno.
fn wsa_errno() -> u32 {
    let e = std::io::Error::last_os_error().raw_os_error().unwrap_or(0);
    match e {
        libc::EWOULDBLOCK | libc::EINPROGRESS => 10035, // WSAEWOULDBLOCK (Windows says so for connect too)
        libc::EALREADY => 10037,
        libc::ENOTSOCK | libc::EBADF => 10038,
        libc::EDESTADDRREQ => 10039,
        libc::EMSGSIZE => 10040,
        libc::EPROTOTYPE => 10041,
        libc::ENOPROTOOPT => 10042,
        libc::EPROTONOSUPPORT => 10043,
        libc::EOPNOTSUPP => 10045,
        libc::EAFNOSUPPORT => 10047,
        libc::EADDRINUSE => 10048,
        libc::EADDRNOTAVAIL => 10049,
        libc::ENETDOWN => 10050,
        libc::ENETUNREACH => 10051,
        libc::ECONNABORTED => 10053,
        libc::ECONNRESET => 10054,
        libc::ENOBUFS => 10055,
        libc::EISCONN => 10056,
        libc::ENOTCONN => 10057,
        libc::ETIMEDOUT => 10060,
        libc::ECONNREFUSED => 10061,
        libc::EHOSTUNREACH => 10065,
        libc::EACCES => 10013,
        libc::EFAULT => 10014,
        libc::EINTR => 10004,
        _ => 10022, // WSAEINVAL
    }
}

/// A host call's result: SOCKET_ERROR and the error set if it failed.
fn check(r: isize) -> u64 {
    if r < 0 {
        set_error(wsa_errno());
        log::trace!("socket call failed: {}", LAST.get());
        SOCKET_ERROR
    } else {
        set_error(0);
        r as u64
    }
}

fn fd(s: u32) -> i32 {
    s.wrapping_sub(BASE) as i32
}

/// Sockets with overlapped operations pending (their host threads): how
/// many, and whether `closesocket` has been called. On Windows closing a
/// socket cancels what's pending on it, each completing with
/// WSA_OPERATION_ABORTED; here a thread blocked in poll isn't woken by a
/// close (macOS), so the threads poll a while at a time and look, and the
/// socket's descriptor is closed when the last of them has ended (not
/// before: its number could be another socket's by then).
static PENDING: std::sync::Mutex<Option<std::collections::HashMap<u32, (u32, bool)>>> = std::sync::Mutex::new(None);

const WSA_OPERATION_ABORTED: u32 = 995;

fn op_begin(s: u32) {
    PENDING.lock().unwrap().get_or_insert_default().entry(s).or_insert((0, false)).0 += 1;
}

fn op_end(s: u32) {
    let mut g = PENDING.lock().unwrap();
    let m = g.get_or_insert_default();
    if let Some(e) = m.get_mut(&s) {
        e.0 -= 1;
        if e.0 == 0 {
            let closing = e.1;
            m.remove(&s);
            if closing {
                unsafe { libc::close(fd(s)) };
            }
        }
    }
}

fn closing(s: u32) -> bool {
    PENDING.lock().unwrap().as_ref().and_then(|m| m.get(&s)).is_some_and(|e| e.1)
}

/// `closesocket`: at once, or (operations pending) shut down, their
/// threads told, closed by the last.
fn close_socket(s: u32) -> u64 {
    {
        let mut g = PENDING.lock().unwrap();
        if let Some(e) = g.get_or_insert_default().get_mut(&s) {
            e.1 = true;
            unsafe { libc::shutdown(fd(s), libc::SHUT_RDWR) };
            return 0;
        }
    }
    check(unsafe { libc::close(fd(s)) } as isize)
}

/// Waits until `f` is ready for `events`, a while at a time, while `s`
/// isn't being closed: false when it is (or the wait fails).
fn wait_ready(s: u32, f: i32, events: i16) -> bool {
    loop {
        if closing(s) {
            return false;
        }
        let mut p = libc::pollfd { fd: f, events, revents: 0 };
        let r = unsafe { libc::poll(&mut p, 1, 100) };
        if r < 0 || p.revents & (libc::POLLNVAL | libc::POLLERR) != 0 {
            return !closing(s) && r >= 0 && p.revents & libc::POLLNVAL == 0;
        }
        if r > 0 {
            return !closing(s);
        }
    }
}

/// A guest sockaddr_in (family, port, address in network order) to the
/// host's.
fn addr_in(at: u32, len: u32) -> Option<libc::sockaddr_in> {
    if at == 0 || len < 8 {
        return None;
    }
    let (family, port, ip) = unsafe { (mem::read_u16(at), mem::read_u16(at + 2), mem::read_u32(at + 4)) };
    let mut a: libc::sockaddr_in = unsafe { std::mem::zeroed() };
    a.sin_len = std::mem::size_of::<libc::sockaddr_in>() as u8;
    a.sin_family = family as u8;
    a.sin_port = port;
    a.sin_addr.s_addr = ip;
    Some(a)
}

/// The host's sockaddr to a guest one (16 bytes), its length written.
fn put_addr(a: &libc::sockaddr_in, at: u32, len_at: u32) {
    if at == 0 {
        return;
    }
    let mut b = [0u8; 16];
    b[0..2].copy_from_slice(&(a.sin_family as u16).to_le_bytes());
    b[2..4].copy_from_slice(&a.sin_port.to_ne_bytes());
    b[4..8].copy_from_slice(&a.sin_addr.s_addr.to_ne_bytes());
    let cap = if len_at != 0 { unsafe { mem::read_u32(len_at) } } else { 16 };
    unsafe { mem::write(at, &b[..cap.min(16) as usize]) };
    if len_at != 0 {
        unsafe { mem::write_u32(len_at, 16) };
    }
}

fn sock_type(f: i32) -> i32 {
    let mut t: i32 = 0;
    let mut l: libc::socklen_t = 4;
    unsafe { libc::getsockopt(f, libc::SOL_SOCKET, libc::SO_TYPE, &mut t as *mut _ as *mut _, &mut l) };
    t
}

fn sa(a: &libc::sockaddr_in) -> *const libc::sockaddr {
    a as *const _ as *const libc::sockaddr
}

/// A Windows fd_set (count, then SOCKETs) into the host's; the fds.
fn fd_set(at: u32, host: &mut libc::fd_set, max: &mut i32) -> Vec<u32> {
    let mut v = Vec::new();
    if at == 0 {
        return v;
    }
    let n = unsafe { mem::read_u32(at) }.min(64);
    for i in 0..n {
        let s = unsafe { mem::read_u32(at + 4 + 4 * i) };
        let f = fd(s);
        if (0..libc::FD_SETSIZE as i32).contains(&f) {
            unsafe { libc::FD_SET(f, host) };
            *max = (*max).max(f + 1);
            v.push(s);
        }
    }
    v
}

/// The ready ones of `socks` back into the guest's fd_set.
fn put_fd_set(at: u32, socks: &[u32], host: &libc::fd_set) {
    if at == 0 {
        return;
    }
    let ready: Vec<u32> = socks.iter().copied().filter(|&s| unsafe { libc::FD_ISSET(fd(s), host) }).collect();
    unsafe {
        mem::write_u32(at, ready.len() as u32);
        for (i, s) in ready.iter().enumerate() {
            mem::write_u32(at + 4 + 4 * i as u32, *s);
        }
    }
}

/// The host's IPv4 addresses, the ones on a network first (for
/// `gethostbyname` of the machine's own name: how the game finds its
/// addresses for LAN).
fn local_addresses() -> Vec<u32> {
    let mut out = Vec::new();
    let mut loopback = Vec::new();
    unsafe {
        let mut ifs: *mut libc::ifaddrs = std::ptr::null_mut();
        if libc::getifaddrs(&mut ifs) == 0 {
            let mut p = ifs;
            while !p.is_null() {
                let a = (*p).ifa_addr;
                if !a.is_null() && (*a).sa_family as i32 == libc::AF_INET && (*p).ifa_flags & libc::IFF_UP as u32 != 0 {
                    let ip = (*(a as *const libc::sockaddr_in)).sin_addr.s_addr;
                    if (*p).ifa_flags & libc::IFF_LOOPBACK as u32 != 0 { loopback.push(ip) } else { out.push(ip) }
                }
                p = (*p).ifa_next;
            }
            libc::freeifaddrs(ifs);
        }
    }
    out.extend(loopback);
    out
}

fn host_name() -> String {
    let mut b = [0u8; 256];
    unsafe { libc::gethostname(b.as_mut_ptr() as *mut _, b.len()) };
    let n = b.iter().position(|&c| c == 0).unwrap_or(0);
    String::from_utf8_lossy(&b[..n]).into_owned()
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
            put_cstr(c.arg(0), c.arg(1), &host_name());
            0
        }),
        "gethostbyname" => stdcall(1, |c| {
            let n = cstr(c.arg(0));
            let ips: Vec<u32> = if n.is_empty() || n.eq_ignore_ascii_case(&host_name()) {
                local_addresses()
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
            let f = unsafe { libc::socket(c.arg(0) as i32, c.arg(1) as i32, c.arg(2) as i32) };
            if f < 0 {
                set_error(wsa_errno());
                return INVALID;
            }
            // No SIGPIPE on a closed peer: Windows gives an error.
            let one: i32 = 1;
            unsafe { libc::setsockopt(f, libc::SOL_SOCKET, libc::SO_NOSIGPIPE, &one as *const _ as *const _, 4) };
            // UDP ports shared (more than Windows does unasked): two clients
            // on one machine both on 6112, where LAN games are announced.
            if c.arg(1) == 2 {
                unsafe {
                    libc::setsockopt(f, libc::SOL_SOCKET, libc::SO_REUSEADDR, &one as *const _ as *const _, 4);
                    libc::setsockopt(f, libc::SOL_SOCKET, libc::SO_REUSEPORT, &one as *const _ as *const _, 4);
                }
            }
            log::debug!("socket({}, {}) = {f}", c.arg(0), c.arg(1));
            (BASE + f as u32) as u64
        }),
        "closesocket" => stdcall(1, |c| close_socket(c.arg(0))),
        "shutdown" => stdcall(2, |c| check(unsafe { libc::shutdown(fd(c.arg(0)), c.arg(1) as i32) } as isize)),
        "bind" | "connect" => {
            let bind = name == "bind";
            stdcall(3, move |c| {
                let Some(mut a) = addr_in(c.arg(1), c.arg(2)) else {
                    set_error(10014);
                    return SOCKET_ERROR;
                };
                // WC3RUN_UDP_PORT=6113: this client's UDP 6112 elsewhere, so
                // a second client on the same machine gets the replies to it
                // (on one port, a reply goes to one of the two).
                if bind && u16::from_be(a.sin_port) == 6112 && sock_type(fd(c.arg(0))) == libc::SOCK_DGRAM {
                    if let Some(p) = std::env::var("WC3RUN_UDP_PORT").ok().and_then(|v| v.parse::<u16>().ok()) {
                        a.sin_port = p.to_be();
                    }
                }
                let len = std::mem::size_of::<libc::sockaddr_in>() as u32;
                let r = unsafe { if bind { libc::bind(fd(c.arg(0)), sa(&a), len) } else { libc::connect(fd(c.arg(0)), sa(&a), len) } };
                let ip = std::net::Ipv4Addr::from(a.sin_addr.s_addr.to_ne_bytes());
                log::debug!("{} {}:{} = {r}", if bind { "bind" } else { "connect" }, ip, u16::from_be(a.sin_port));
                check(r as isize)
            })
        }
        "listen" => stdcall(2, |c| check(unsafe { libc::listen(fd(c.arg(0)), c.arg(1) as i32) } as isize)),
        "accept" => stdcall(3, |c| {
            let mut a: libc::sockaddr_in = unsafe { std::mem::zeroed() };
            let mut len = std::mem::size_of::<libc::sockaddr_in>() as libc::socklen_t;
            let f = unsafe { libc::accept(fd(c.arg(0)), &mut a as *mut _ as *mut _, &mut len) };
            if f < 0 {
                set_error(wsa_errno());
                return INVALID;
            }
            let one: i32 = 1;
            unsafe { libc::setsockopt(f, libc::SOL_SOCKET, libc::SO_NOSIGPIPE, &one as *const _ as *const _, 4) };
            put_addr(&a, c.arg(1), c.arg(2));
            (BASE + f as u32) as u64
        }),
        "getsockname" | "getpeername" => {
            let peer = name == "getpeername";
            stdcall(3, move |c| {
                let mut a: libc::sockaddr_in = unsafe { std::mem::zeroed() };
                let mut len = std::mem::size_of::<libc::sockaddr_in>() as libc::socklen_t;
                let p = &mut a as *mut _ as *mut _;
                let r = unsafe { if peer { libc::getpeername(fd(c.arg(0)), p, &mut len) } else { libc::getsockname(fd(c.arg(0)), p, &mut len) } };
                if r == 0 {
                    put_addr(&a, c.arg(1), c.arg(2));
                }
                check(r as isize)
            })
        }
        "send" => stdcall(4, |c| {
            let r = unsafe { libc::send(fd(c.arg(0)), c.arg(1) as usize as *const _, c.arg(2) as usize, c.arg(3) as i32) };
            check(r)
        }),
        "recv" => stdcall(4, |c| {
            let r = unsafe { libc::recv(fd(c.arg(0)), c.arg(1) as usize as *mut _, c.arg(2) as usize, c.arg(3) as i32) };
            check(r)
        }),
        "sendto" => stdcall(6, |c| {
            let to = addr_in(c.arg(4), c.arg(5));
            if let Some(a) = &to {
                log::trace!("sendto {}:{} {} bytes", std::net::Ipv4Addr::from(a.sin_addr.s_addr.to_ne_bytes()), u16::from_be(a.sin_port), c.arg(2));
            }
            let r = unsafe {
                match &to {
                    Some(a) => libc::sendto(fd(c.arg(0)), c.arg(1) as usize as *const _, c.arg(2) as usize, c.arg(3) as i32, sa(a), std::mem::size_of::<libc::sockaddr_in>() as u32),
                    None => libc::send(fd(c.arg(0)), c.arg(1) as usize as *const _, c.arg(2) as usize, c.arg(3) as i32),
                }
            };
            check(r)
        }),
        "recvfrom" => stdcall(6, |c| {
            let mut a: libc::sockaddr_in = unsafe { std::mem::zeroed() };
            let mut len = std::mem::size_of::<libc::sockaddr_in>() as libc::socklen_t;
            let r = unsafe { libc::recvfrom(fd(c.arg(0)), c.arg(1) as usize as *mut _, c.arg(2) as usize, c.arg(3) as i32, &mut a as *mut _ as *mut _, &mut len) };
            if r >= 0 {
                put_addr(&a, c.arg(4), c.arg(5));
                log::trace!("recvfrom {}:{} {r} bytes", std::net::Ipv4Addr::from(a.sin_addr.s_addr.to_ne_bytes()), u16::from_be(a.sin_port));
            }
            // A datagram bigger than the buffer: Windows says WSAEMSGSIZE.
            check(r)
        }),
        "ioctlsocket" => stdcall(3, |c| {
            let (s, cmd, argp) = (fd(c.arg(0)), c.arg(1), c.arg(2));
            match cmd {
                0x8004_667E => {
                    // FIONBIO
                    let on = unsafe { mem::read_u32(argp) } != 0;
                    let fl = unsafe { libc::fcntl(s, libc::F_GETFL) };
                    let fl = if on { fl | libc::O_NONBLOCK } else { fl & !libc::O_NONBLOCK };
                    check(unsafe { libc::fcntl(s, libc::F_SETFL, fl) } as isize).min(0)
                }
                0x4004_667F => {
                    // FIONREAD
                    let mut n: libc::c_int = 0;
                    let r = unsafe { libc::ioctl(s, libc::FIONREAD, &mut n) };
                    if r == 0 {
                        unsafe { mem::write_u32(argp, n as u32) };
                    }
                    check(r as isize)
                }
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
                let (s, level, opt, val, len) = (fd(c.arg(0)), c.arg(1) as i32, c.arg(2) as i32, c.arg(3), c.arg(4));
                // Windows' SO_DONTLINGER is ~SO_LINGER.
                if level == 0xFFFF && opt == !0x80 {
                    if set {
                        let off = unsafe { mem::read_u32(val) } != 0;
                        let l = libc::linger { l_onoff: !off as i32, l_linger: 0 };
                        return check(unsafe { libc::setsockopt(s, libc::SOL_SOCKET, libc::SO_LINGER, &l as *const _ as *const _, 8) } as isize);
                    }
                    return 0;
                }
                // Windows' own: SO_UPDATE_ACCEPT_CONTEXT, SO_UPDATE_CONNECT_CONTEXT
                // (an AcceptEx'd or ConnectEx'd socket made like the others),
                // SO_CONDITIONAL_ACCEPT, SO_EXCLUSIVEADDRUSE: nothing to do here.
                if level == 0xFFFF && (matches!(opt, 0x700B | 0x7010 | 0x3002) || opt == !4) {
                    set_error(0);
                    return 0;
                }
                let level = if level == 0xFFFF { libc::SOL_SOCKET } else { level };
                if set {
                    // A BOOL or an int (Windows may pass fewer bytes).
                    let v: i32 = if len >= 4 { unsafe { mem::read_u32(val) as i32 } } else if len > 0 { unsafe { *(val as usize as *const u8) as i32 } } else { 0 };
                    if opt == libc::SO_LINGER && level == libc::SOL_SOCKET {
                        let (on, secs) = unsafe { (mem::read_u16(val), mem::read_u16(val + 2)) };
                        let l = libc::linger { l_onoff: on as i32, l_linger: secs as i32 };
                        return check(unsafe { libc::setsockopt(s, level, opt, &l as *const _ as *const _, 8) } as isize);
                    }
                    let r = unsafe { libc::setsockopt(s, level, opt, &v as *const _ as *const _, 4) };
                    if r < 0 {
                        log::debug!("setsockopt({level:#x}, {opt:#x}, {v}): {}", std::io::Error::last_os_error());
                    }
                    if level == libc::SOL_SOCKET && opt == libc::SO_REUSEADDR {
                        unsafe { libc::setsockopt(s, level, libc::SO_REUSEPORT, &v as *const _ as *const _, 4) };
                    }
                    check(r as isize)
                } else {
                    let mut v: i32 = 0;
                    let mut l: libc::socklen_t = 4;
                    let r = unsafe { libc::getsockopt(s, level, opt, &mut v as *mut _ as *mut _, &mut l) };
                    if r == 0 {
                        unsafe {
                            mem::write_u32(val, v as u32);
                            mem::write_u32(len, 4);
                        }
                    }
                    check(r as isize)
                }
            })
        }
        "select" => stdcall(5, |c| {
            let (rd, wr, ex, tv) = (c.arg(1), c.arg(2), c.arg(3), c.arg(4));
            let mut sets: [libc::fd_set; 3] = unsafe { std::mem::zeroed() };
            for s in sets.iter_mut() {
                unsafe { libc::FD_ZERO(s) };
            }
            let mut max = 0;
            let r_s = fd_set(rd, &mut sets[0], &mut max);
            let w_s = fd_set(wr, &mut sets[1], &mut max);
            let e_s = fd_set(ex, &mut sets[2], &mut max);
            let mut t = libc::timeval { tv_sec: 0, tv_usec: 0 };
            let tp = if tv != 0 {
                unsafe {
                    t.tv_sec = mem::read_u32(tv) as i32 as libc::time_t;
                    t.tv_usec = mem::read_u32(tv + 4) as i32;
                }
                &mut t as *mut _
            } else {
                std::ptr::null_mut()
            };
            let [ref mut a, ref mut b, ref mut e] = sets;
            let r = unsafe { libc::select(max, a, b, e, tp) };
            if r >= 0 {
                put_fd_set(rd, &r_s, &sets[0]);
                put_fd_set(wr, &w_s, &sets[1]);
                put_fd_set(ex, &e_s, &sets[2]);
            }
            check(r as isize)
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
            let (l, s, buf, recv_len, local_len, ov) = (fd(c.arg(0)), c.arg(1), c.arg(2), c.arg(3), c.arg(4), c.arg(7));
            let accept = s;
            let lh = c.arg(0);
            op_begin(lh);
            std::thread::spawn(move || {
                let mut a: libc::sockaddr_in = unsafe { std::mem::zeroed() };
                let mut len = std::mem::size_of::<libc::sockaddr_in>() as libc::socklen_t;
                // The listening socket may be non-blocking (AcceptEx doesn't
                // care on Windows): wait for a connection, then take it.
                let f = loop {
                    if !wait_ready(lh, l, libc::POLLIN) {
                        break -1;
                    }
                    let f = unsafe { libc::accept(l, &mut a as *mut _ as *mut _, &mut len) };
                    if f >= 0 || std::io::Error::last_os_error().raw_os_error() != Some(libc::EWOULDBLOCK) {
                        break f;
                    }
                };
                if f < 0 {
                    let e = if closing(lh) { WSA_OPERATION_ABORTED } else { wsa_errno() };
                    log::debug!("AcceptEx on {}: error {e}", l);
                    super::sync::complete(BASE + l as u32, 0, ov, e);
                    op_end(lh);
                    return;
                }
                // The accepted connection takes the socket the game gave.
                unsafe {
                    libc::dup2(f, fd(accept));
                    libc::close(f);
                    let one: i32 = 1;
                    libc::setsockopt(fd(accept), libc::SOL_SOCKET, libc::SO_NOSIGPIPE, &one as *const _ as *const _, 4);
                }
                let mut local: libc::sockaddr_in = unsafe { std::mem::zeroed() };
                let mut ll = std::mem::size_of::<libc::sockaddr_in>() as libc::socklen_t;
                unsafe { libc::getsockname(fd(accept), &mut local as *mut _ as *mut _, &mut ll) };
                // Our layout (GetAcceptExSockaddrs reads it back): after the
                // received data, the local address, then the remote one.
                put_addr(&local, buf + recv_len, 0);
                put_addr(&a, buf + recv_len + local_len, 0);
                let ip = std::net::Ipv4Addr::from(a.sin_addr.s_addr.to_ne_bytes());
                log::debug!("AcceptEx: {ip}:{} on {accept:#x}", u16::from_be(a.sin_port));
                super::sync::complete(BASE + l as u32, 0, ov, 0);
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
                    let mut total = 0u32;
                    for (p, len) in &parts {
                        // Overlapped I/O doesn't care whether the socket is
                        // non-blocking: wait until it's ready.
                        let r = loop {
                            let r = unsafe {
                                if recv { libc::recv(fd(s), *p as usize as *mut _, *len as usize, 0) } else { libc::send(fd(s), *p as usize as *const _, *len as usize, 0) }
                            };
                            if r >= 0 || std::io::Error::last_os_error().raw_os_error() != Some(libc::EWOULDBLOCK) || ov == 0 {
                                break r;
                            }
                            if !wait_ready(s, fd(s), if recv { libc::POLLIN } else { libc::POLLOUT }) {
                                break -1;
                            }
                        };
                        if r < 0 {
                            return (total, wsa_errno());
                        }
                        total += r as u32;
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
