//! The fog of war's bytes: Game.dll 1.26a +0x73b230 (`Bytes_AddClamped`),
//! by which a piece's fog and its shadow map's level are added each time
//! the fog changes (`Terrain_MixFogCell`). The original is MMX, which the
//! emulator runs an instruction at a time.

use super::softfloat::{rd, Floats};
use super::Replacement;
use crate::cpu::{Call, Cpu};
use crate::hook;
use crate::mem;

/// (a, a's row, b, b's row, out, out's row, &rect: the top, left, bottom,
/// right): out = a + b, at most 255 a byte, by eights from the row's last
/// to its first, as the original. 0 and nothing done when something isn't
/// on 8 bytes or the eights would go past the rect: the caller adds byte
/// by byte then.
fn add_clamped(a: u32, a_row: u32, b: u32, b_row: u32, out: u32, out_row: u32, rect: u32) -> u32 {
    let (top, left, bottom, right) = (rd(rect), rd(rect + 4), rd(rect + 8), rd(rect + 12));
    let first = left & !7;
    let n = (right & !7).wrapping_sub(first) as i32 / 8;
    if (a | a_row | b | b_row | out | out_row) & 7 != 0 || n <= 0 || first.wrapping_add(n as u32 * 8) as i32 > right.wrapping_sub(left) as i32 {
        return 0;
    }
    let (mut a, mut b, mut out) = (a.wrapping_add(first), b.wrapping_add(first), out.wrapping_add(first));
    let mut rows = bottom.wrapping_sub(top);
    loop {
        crate::cpu::emu::written(out, n as u32 * 8);
        for i in (0..n as usize).rev() {
            unsafe {
                let x = (a as usize as *const [u8; 8]).add(i).read();
                let y = (b as usize as *const [u8; 8]).add(i).read();
                (out as usize as *mut [u8; 8]).add(i).write(std::array::from_fn(|k| x[k].saturating_add(y[k])));
            }
        }
        (a, b, out) = (a.wrapping_add(a_row), b.wrapping_add(b_row), out.wrapping_add(out_row));
        rows = rows.wrapping_sub(1);
        if rows == 0 {
            return 1;
        }
    }
}

fn add_clamped_h(c: &mut Call) -> u64 {
    let s = [c.arg(0), c.arg(1), c.arg(2), c.arg(3), c.arg(4)];
    add_clamped(c.ecx, c.edx, s[0], s[1], s[2], s[3], s[4]) as u64
}

/// Two copies of a page of random bytes, the three pictures in it at random
/// places (often one over another, now and then off 8 bytes), the rect in
/// front.
fn check_add_clamped(cpu: &mut dyn Cpu) -> Result<usize, String> {
    const SIZE: u32 = 0x4000;
    const N: usize = 4000;
    let page = mem::map(0, 2 * SIZE, false).map_err(|e| e.to_string())?;
    let mut fl = Floats(0x5A5A_1234_9876_0F0F);
    let mut done = 0;
    let mut r = Ok(N);
    for i in 0..N {
        let mut off = |of: u32| if fl.bits() % 40 == 0 { fl.bits() % of } else { fl.bits() % of & !7 };
        let (at, row) = ([off(0x800), off(0x800), off(0x800)], [off(0x80), off(0x80), off(0x80)]);
        let left = if fl.bits() % 8 == 0 { fl.bits() % 24 } else { fl.bits() % 3 };
        let top = fl.bits() % 9;
        let rect = [top, left, top + 1 + fl.bits() % 24, left + fl.bits() % 72];
        for w in 0..SIZE / 4 {
            let v = rect.get(w as usize).copied().unwrap_or_else(|| fl.bits());
            unsafe {
                mem::write_u32(page + 4 * w, v);
                mem::write_u32(page + SIZE + 4 * w, v);
            }
        }
        let p = |base: u32, k: usize| base + 0x100 + 0x800 * k as u32 / 2 + at[k];
        let theirs = hook::call_fast(cpu, ADD_CLAMPED.at, p(page, 0), row[0], &[p(page, 1), row[1], p(page, 2), row[2], page]) as u32;
        let q = page + SIZE;
        let ours = add_clamped(p(q, 0), row[0], p(q, 1), row[1], p(q, 2), row[2], q);
        done += ours as usize;
        let (t, o) = unsafe { (mem::slice(page, SIZE), mem::slice(q, SIZE)) };
        if theirs != ours || t != o {
            let k = (0..SIZE as usize).find(|&k| t[k] != o[k]);
            r = Err(format!("input {i}: the original gives {theirs}, ours {ours}; the first byte apart {k:?}"));
            break;
        }
    }
    mem::unmap(page);
    if r.is_ok() && done < N / 4 {
        return Err(format!("only {done} of {N} inputs added anything"));
    }
    r
}

pub const ADD_CLAMPED: Replacement = Replacement { eax: false,
    name: "Bytes_AddClamped",
    at: 0x6F73_B230,
    // push ebp; mov ebp, esp; sub esp, 0x10; push ebx; mov ebx, [ebp+0x18]
    starts: &[0x55, 0x8B, 0xEC, 0x83, 0xEC, 0x10, 0x53, 0x8B, 0x5D, 0x18],
    pop: 0x14,
    handler: add_clamped_h,
    check: Some(check_add_clamped),
};
