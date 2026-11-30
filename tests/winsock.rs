//! Winsock as the game calls it (wsock32 by ordinal), on the host's
//! sockets: UDP with select and the sender's address, TCP with a
//! non-blocking connect, a port shared by two sockets (SO_REUSEADDR).

use wc3_run::cpu::{self, Cpu};
use wc3_run::{mem, win};

struct W<'a, C: Cpu>(&'a mut C);

impl<C: Cpu> W<'_, C> {
    fn call(&mut self, ord: u32, args: &[u32]) -> u32 {
        let f = win::import(self.0, "wsock32.dll", &format!("#{ord}")).unwrap();
        self.0.call(f, args)
    }
}

fn sockaddr(at: u32, ip: [u8; 4], port: u16) {
    let mut b = [0u8; 16];
    b[0] = 2;
    b[2..4].copy_from_slice(&port.to_be_bytes());
    b[4..8].copy_from_slice(&ip);
    unsafe { mem::write(at, &b) };
}

#[test]
fn sockets() {
    let mut cpu = cpu::new().unwrap();
    win::thread::main_thread(&mut cpu).unwrap();
    let m = mem::map(0, 0x10000, false).unwrap();
    let mut w = W(&mut cpu);
    assert_eq!(w.call(115, &[0x202, m]), 0); // WSAStartup

    // UDP: two sockets on one port (SO_REUSEADDR = 4, SOL_SOCKET 0xFFFF).
    let port = 46112;
    let (a, b) = (w.call(23, &[2, 2, 17]), w.call(23, &[2, 2, 17]));
    unsafe { mem::write_u32(m + 0x100, 1) };
    for s in [a, b] {
        assert_eq!(w.call(21, &[s, 0xFFFF, 4, m + 0x100, 4]), 0);
        sockaddr(m + 0x200, [0, 0, 0, 0], port);
        assert_eq!(w.call(2, &[s, m + 0x200, 16]), 0, "bind {s:#x}");
    }
    let c = w.call(23, &[2, 2, 17]);
    sockaddr(m + 0x200, [127, 0, 0, 1], port);
    unsafe { mem::write(m + 0x300, b"hello") };
    assert_eq!(w.call(20, &[c, m + 0x300, 5, 0, m + 0x200, 16]), 5); // sendto
    // select on both (fd_set: count, sockets), 1 s.
    unsafe {
        mem::write_u32(m + 0x400, 2);
        mem::write_u32(m + 0x404, a);
        mem::write_u32(m + 0x408, b);
        mem::write_u32(m + 0x500, 1);
        mem::write_u32(m + 0x504, 0);
    }
    assert!(w.call(18, &[0, m + 0x400, 0, 0, m + 0x500]) >= 1);
    let ready = unsafe { mem::read_u32(m + 0x404) };
    unsafe { mem::write_u32(m + 0x610, 16) };
    assert_eq!(w.call(17, &[ready, m + 0x700, 64, 0, m + 0x600, m + 0x610]), 5); // recvfrom
    assert_eq!(unsafe { mem::slice(m + 0x700, 5) }, b"hello");
    assert_eq!(unsafe { mem::read_u16(m + 0x600) }, 2);
    assert_eq!(unsafe { mem::slice(m + 0x604, 4) }, [127, 0, 0, 1]);

    // TCP: listen, a non-blocking connect (WSAEWOULDBLOCK, 10035), accept.
    let l = w.call(23, &[2, 1, 6]);
    sockaddr(m + 0x200, [127, 0, 0, 1], 0);
    assert_eq!(w.call(2, &[l, m + 0x200, 16]), 0);
    unsafe { mem::write_u32(m + 0x210, 16) };
    assert_eq!(w.call(6, &[l, m + 0x200, m + 0x210]), 0); // getsockname: the port
    assert_eq!(w.call(13, &[l, 5]), 0);
    let t = w.call(23, &[2, 1, 6]);
    unsafe { mem::write_u32(m + 0x100, 1) };
    assert_eq!(w.call(12, &[t, 0x8004_667E, m + 0x100]), 0); // FIONBIO
    let r = w.call(4, &[t, m + 0x200, 16]);
    if r != 0 {
        assert_eq!(w.call(111, &[]), 10035);
    }
    unsafe { mem::write_u32(m + 0x610, 16) };
    let s = w.call(1, &[l, m + 0x600, m + 0x610]);
    assert_ne!(s, 0xFFFF_FFFF);
    // Writable once connected.
    unsafe {
        mem::write_u32(m + 0x400, 1);
        mem::write_u32(m + 0x404, t);
    }
    assert_eq!(w.call(18, &[0, 0, m + 0x400, 0, m + 0x500]), 1);
    assert_eq!(w.call(19, &[t, m + 0x300, 5, 0]), 5);
    assert_eq!(w.call(16, &[s, m + 0x700, 64, 0]), 5);
    for x in [a, b, c, l, t, s] {
        assert_eq!(w.call(3, &[x]), 0);
    }
}
