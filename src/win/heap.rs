//! The guest's heap (`HeapAlloc`, `malloc` ...): blocks of size classes in
//! arenas from `mem`, the big ones regions of their own. One heap whatever
//! handle the game names (`HeapCreate` gives handles to it).

use crate::mem;
use std::collections::HashMap;
use std::sync::Mutex;

const ARENA: u32 = 16 << 20;
/// Bigger than this: a region of its own.
const BIG: u32 = 256 << 10;

struct Heap {
    /// Free blocks per class.
    free: Vec<Vec<u32>>,
    /// A block's class (`BIG..`: its size, a region).
    sizes: HashMap<u32, u32>,
    arena: u32,
    arena_end: u32,
}

static HEAP: Mutex<Option<Heap>> = Mutex::new(None);

/// The class of a size: 16-byte steps to 1 KB, then powers of two.
fn class(size: u32) -> (usize, u32) {
    let size = size.max(1);
    if size <= 1024 {
        let c = size.div_ceil(16);
        (c as usize - 1, c * 16)
    } else {
        let p = size.next_power_of_two();
        (64 + (p.trailing_zeros() - 11) as usize, p)
    }
}

/// `size` bytes, zeroed, 16-byte aligned; 0 if there's no room.
pub fn alloc(size: u32) -> u32 {
    if size > BIG {
        return match mem::map(0, size, true) {
            Ok(a) => {
                HEAP.lock().unwrap().get_or_insert_with(new).sizes.insert(a, size);
                a
            }
            Err(_) => 0,
        };
    }
    let (c, csize) = class(size);
    let mut h = HEAP.lock().unwrap();
    let h = h.get_or_insert_with(new);
    let a = if let Some(a) = h.free.get_mut(c).and_then(|f| f.pop()) {
        mem::journal(a, csize as usize);
        unsafe { std::ptr::write_bytes(a as usize as *mut u8, 0, csize as usize) };
        a
    } else {
        if h.arena + csize > h.arena_end {
            match mem::map(0, ARENA, true) {
                Ok(a) => (h.arena, h.arena_end) = (a, a + ARENA),
                Err(_) => return 0,
            }
        }
        let a = h.arena;
        h.arena += csize;
        a
    };
    h.sizes.insert(a, csize);
    a
}

fn new() -> Heap {
    Heap { free: vec![Vec::new(); 64 + 8], sizes: HashMap::new(), arena: 0, arena_end: 0 }
}

/// Gives a block back; false if it isn't one.
pub fn free(at: u32) -> bool {
    let mut h = HEAP.lock().unwrap();
    let h = h.get_or_insert_with(new);
    match h.sizes.remove(&at) {
        Some(size) if size > BIG => {
            super::virtual_mem::forget(at, at + size);
            mem::unmap(at);
            true
        }
        Some(size) => {
            h.free[class(size).0].push(at);
            true
        }
        None => false,
    }
}

/// A block's usable size.
pub fn size(at: u32) -> Option<u32> {
    HEAP.lock().unwrap().as_ref()?.sizes.get(&at).copied()
}

/// A block made `size` bytes, its bytes kept (moved if it must); 0 if
/// there's no room (the block kept).
pub fn realloc(at: u32, size: u32) -> u32 {
    if at == 0 {
        return alloc(size);
    }
    let Some(old) = self::size(at) else { return 0 };
    if size <= old && (old <= BIG || size > BIG) {
        return at;
    }
    let new = alloc(size);
    if new != 0 {
        mem::journal(new, old.min(size) as usize);
        unsafe { std::ptr::copy_nonoverlapping(at as usize as *const u8, new as usize as *mut u8, old.min(size) as usize) };
        free(at);
    }
    new
}
