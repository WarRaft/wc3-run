//! The game's ijl15.dll against ours (blp-rs's `ijl`): JPEGs decoded by
//! both as the game asks for a BLP's mip (`IJL_JBUFF_READWHOLEIMAGE`, four
//! channels, no color conversion), the pixels and the code returned
//! compared. `WC3RUN_IJL=1 cargo run --release --example ijl -- <the
//! folder with ijl15.dll> <file.jpg>...`
use wc3_run::cpu::{self, Cpu};
use wc3_run::{loader, mem, win};

/// The first frame's width and height (a JPEG's SOFn).
fn size(b: &[u8]) -> Option<(u32, u32)> {
    let mut i = 2;
    while i + 9 < b.len() {
        if b[i] != 0xFF {
            return None;
        }
        if matches!(b[i + 1], 0xC0..=0xC3) {
            let n = |k: usize| (b[k] as u32) << 8 | b[k + 1] as u32;
            return Some((n(i + 7), n(i + 5)));
        }
        i += 2 + ((b[i + 2] as usize) << 8 | b[i + 3] as usize);
    }
    None
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut cpu = cpu::new().unwrap();
    win::thread::main_thread(&mut cpu).unwrap();
    win::fs::set_game(std::path::Path::new(&args[0]));
    loader::add_dir(&args[0]);
    let dll = loader::load(&mut cpu, "ijl15.dll", true).unwrap().expect("ijl15.dll (WC3RUN_IJL=1)");
    let f = |n: &str| loader::export(dll, n).unwrap();
    let (init, free, read) = (f("ijlInit"), f("ijlFree"), f("ijlRead"));
    for file in &args[1..] {
        let b = std::fs::read(file).unwrap();
        let Some((w, h)) = size(&b) else {
            println!("{file}: no frame");
            continue;
        };
        let (data, out, p) = (mem::map(0, b.len() as u32 + 64, false).unwrap(), mem::map(0, 1 << 22, false).unwrap(), mem::map(0, 0x6000, false).unwrap());
        // IJL_DIB=<w>x<h>: asked for at another size than the JPEG's.
        let (w, h) = std::env::var("IJL_DIB").ok().and_then(|v| v.split_once('x').map(|(a, b)| (a.parse().unwrap(), b.parse().unwrap()))).unwrap_or((w, h));
        // What the library leaves alone is told by what was there.
        unsafe { mem::write(data, &b) };
        unsafe { mem::write(out, &vec![0xCD; (w * h * 4) as usize]) };
        cpu.call(init, &[p]);
        for (i, v) in [(1, out), (2, w), (3, h), (4, 0), (5, 4), (6, 0xFF), (9, data), (10, b.len() as u32), (11, w), (12, h), (13, 4), (14, 0xFF), (16, 0)] {
            unsafe { mem::write_u32(p + 4 * i, v) };
        }
        let r = cpu.call(read, &[p, 3]) as i32;
        let theirs = unsafe { mem::slice(out, w * h * 4) }.to_vec();
        cpu.call(free, &[p]);
        let left: Vec<usize> = (0..4).map(|c| theirs.iter().skip(c).step_by(4).filter(|&&x| x == 0xCD).count()).collect();
        let told: Vec<u32> = [11, 12, 13].iter().map(|i| unsafe { mem::read_u32(p + 4 * i) }).collect();
        let name = file.rsplit('/').next().unwrap();
        match blp::ijl::image(&b) {
            Some(i) => {
                let mut ours = vec![0xCD; (w * h * 4) as usize];
                for y in 0..h.min(i.full.1) {
                    for x in 0..w.min(i.full.0) {
                        for c in 0..i.channels {
                            ours[((y * w + x) * 4) as usize + c] = i.pixels[((y * i.full.0 + x) * 4) as usize + c];
                        }
                    }
                }
                let d: Vec<i32> = ours.iter().zip(&theirs).map(|(a, b)| (*a as i32 - *b as i32).abs()).filter(|&d| d > 0).collect();
                let same = if r == 0 && d.is_empty() { "same" } else { "DIFFERS" };
                println!("{same} {name}: {w}x{h} theirs {r}, {} channels, differs in {} of {} (at most {})", i.channels, d.len(), ours.len(), d.iter().max().unwrap_or(&0));
            }
            None => println!("{} {name}: {w}x{h} theirs {r} (left alone by channel: {left:?}; JPG {told:?}), ours none", if r == 0 { "DIFFERS" } else { "same" }),
        }
    }
}
