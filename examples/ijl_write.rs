//! The game's ijl15.dll writing JPEGs as a BLP's mip is one (four
//! channels, no color conversion: `IJL_OTHER` both sides, the whole image
//! to bytes: `IJL_JBUFF_WRITEWHOLEIMAGE`) against ours (blp-rs's
//! `ijl_write`): pictures of many sizes and kinds at many qualities, the
//! bytes compared. `WC3RUN_IJL=1 cargo run --release --example ijl_write
//! -- <the folder with ijl15.dll> [picture...]` (pictures: read as RGBA,
//! given as B, G, R, A). `IJL_ALL=1`: every quality; `IJL_MANY=<n>`: n
//! more pictures of random sizes.
use wc3_run::cpu::{self, Cpu};
use wc3_run::{loader, mem, win};

/// A picture of `w` x `h` of a kind: noise, gradients, flat, edges.
fn made(kind: u32, w: u32, h: u32, seed: u32) -> Vec<u8> {
    let mut s = seed.wrapping_mul(2654435761).wrapping_add(1);
    let mut rnd = || {
        s ^= s << 13;
        s ^= s >> 17;
        s ^= s << 5;
        s
    };
    (0..w * h)
        .flat_map(|i| {
            let (x, y) = (i % w, i / w);
            let r = rnd();
            match kind {
                0 => r.to_le_bytes(),
                1 => [(x * 255 / w.max(1)) as u8, (y * 255 / h.max(1)) as u8, ((x + y) * 7) as u8, (r & 0xFF) as u8],
                2 => [0, 255, 128, 255],
                _ => [if (x / 3 + y / 5) % 2 == 0 { 255 } else { 0 }, (x * y) as u8, (r >> 24) as u8 | 0x80, if x > w / 2 { 0 } else { 255 }],
            }
        })
        .collect()
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut cpu = cpu::new().unwrap();
    win::thread::main_thread(&mut cpu).unwrap();
    win::fs::set_game(std::path::Path::new(&args[0]));
    loader::add_dir(&args[0]);
    let dll = loader::load(&mut cpu, "ijl15.dll", true).unwrap().expect("ijl15.dll (WC3RUN_IJL=1)");
    let f = |n: &str| loader::export(dll, n).unwrap();
    let (init, free, write) = (f("ijlInit"), f("ijlFree"), f("ijlWrite"));
    let (dib, jpg, p) = (mem::map(0, 1 << 24, false).unwrap(), mem::map(0, 1 << 25, false).unwrap(), mem::map(0, 0x6000, false).unwrap());
    let mut theirs = |bgra: &[u8], w: u32, h: u32, q: u32| -> Vec<u8> {
        unsafe { mem::write(dib, bgra) };
        cpu.call(init, &[p]);
        // DIBBytes, DIBWidth, DIBHeight, DIBPadBytes, DIBChannels, DIBColor;
        // JPGBytes, JPGSizeBytes, JPGWidth, JPGHeight, JPGChannels,
        // JPGColor, JPGSubsampling (none), jquality.
        for (i, v) in [(1, dib), (2, w), (3, h), (4, 0), (5, 4), (6, 0xFF), (8, 0), (9, jpg), (10, 1 << 25), (11, w), (12, h), (13, 4), (14, 0xFF), (15, 0), (20, q)] {
            unsafe { mem::write_u32(p + 4 * i, v) };
        }
        let r = cpu.call(write, &[p, 9]) as i32;
        assert_eq!(r, 0, "ijlWrite {w}x{h} q{q}");
        let n = unsafe { mem::read_u32(p + 4 * 10) };
        let out = unsafe { mem::slice(jpg, n) }.to_vec();
        cpu.call(free, &[p]);
        out
    };
    let mut cases: Vec<(String, Vec<u8>, u32, u32)> = Vec::new();
    for (w, h) in [(1, 1), (2, 1), (1, 2), (4, 4), (7, 5), (8, 8), (9, 17), (16, 16), (31, 33), (64, 64), (128, 32), (256, 256)] {
        for kind in 0..4 {
            cases.push((format!("kind {kind} {w}x{h}"), made(kind, w, h, w * 31 + h + kind), w, h));
        }
    }
    // IJL_MANY=<n>: n more, of random sizes and kinds.
    let many: u32 = std::env::var("IJL_MANY").ok().and_then(|v| v.parse().ok()).unwrap_or(0);
    for i in 0..many {
        let (w, h) = (1 + (i * 7919 + 13) % 300, 1 + (i * 104729 + 7) % 200);
        cases.push((format!("random {i} {w}x{h}"), made(i % 4, w, h, i), w, h));
    }
    for file in &args[1..] {
        let img = blp::AnyImage::from_buffer(&std::fs::read(file).unwrap()).unwrap().decode_frame(0).unwrap();
        let (w, h) = img.dimensions();
        cases.push((file.rsplit('/').next().unwrap().to_string(), img.pixels().flat_map(|p| [p[2], p[1], p[0], p[3]]).collect(), w, h));
    }
    let (mut same, mut all) = (0, 0);
    for (name, bgra, w, h) in &cases {
        // IJL_ALL=1: every quality.
        let qs: Vec<u32> = if std::env::var("IJL_ALL").is_ok_and(|v| v == "1") { (1..=100).collect() } else { vec![1, 10, 25, 49, 50, 51, 75, 80, 85, 90, 99, 100] };
        for q in qs {
            let (a, b) = (theirs(bgra, *w, *h, q), blp::ijl_write::write(bgra, *w, *h, q as u8));
            all += 1;
            if a == b {
                same += 1;
            } else if all - same <= 12 {
                let at = a.iter().zip(&b).position(|(x, y)| x != y).unwrap_or(a.len().min(b.len()));
                println!("DIFFERS {name} q{q}: theirs {} ours {} bytes, first at {at}: {:02x?} / {:02x?}", a.len(), b.len(), &a[at.saturating_sub(2)..(at + 6).min(a.len())], &b[at.saturating_sub(2)..(at + 6).min(b.len())]);
            }
        }
    }
    println!("{same} of {all} the same");
}
