//! Storm's Huffman (1.26a: undoing 0x1500e870, packing 0x1500e970, the
//! tree 0x1500e0c0..0x1500e7c0) in Rust, Storm's steps on Storm's own
//! structure: the nodes in a list by weight (the lightest first), the tree
//! over them, the 7-bit quick table with its generation (one more with
//! each change of places). Bad input as
//! Storm's: read on past its end (`Io`), and a tree with no room for one
//! more branch written over its own list, where Storm faults (`Fault`).

use super::unpack::{Fault, Io};
use crate::mem;

include!("huff_weights.rs");

/// The nodes Storm has room for (0x100 bytes, the end 0x100, a new byte
/// 0x101, and what joins them), and the list's own link after them.
const NODES: usize = 0x203;
const LIST: usize = NODES;
const NONE: u16 = 0xFFFF;
const END: u32 = 0x100;
const NEW: u32 = 0x101;
/// Storm's table of weights, a type 0x102 bytes.
const WEIGHTS_AT: u32 = 0x1504_2140;

#[derive(Clone, Copy)]
struct Node {
    /// The list's: `LIST` its end.
    prev: u16,
    next: u16,
    value: u32,
    weight: u32,
    parent: u16,
    /// Its lighter one's (the other the one after it in the list).
    child: u16,
}

#[derive(Clone, Copy, Default)]
struct Quick {
    generation: u32,
    bits: u32,
    /// The value, or (more than 7 bits) the node 7 bits down.
    value: u32,
}

struct Tree {
    /// Type 0: each byte's weight up as it comes.
    adapts: bool,
    generation: u32,
    nodes: [Node; NODES + 1],
    used: usize,
    of: [u16; 0x102],
}

/// A type's weights: ours, or (a type Storm has none for) what lies in
/// Storm's data where they would be, as Storm reads it.
fn weights(kind: u8) -> Vec<u8> {
    match WEIGHTS.get(kind as usize) {
        Some(w) => w.to_vec(),
        None => unsafe { mem::slice(WEIGHTS_AT + kind as u32 * 0x102, 0x100) }.to_vec(),
    }
}

impl Tree {
    /// 0x1500e0c0: a leaf for each byte with a weight, the end and "a new
    /// byte" of weight 1 before them, then the two lightest left joined
    /// till one's left.
    fn new(kind: u8) -> Tree {
        let empty = Node { prev: LIST as u16, next: LIST as u16, value: 0, weight: 0, parent: NONE, child: NONE };
        let mut t = Tree { adapts: kind == 0, generation: 1, nodes: [empty; NODES + 1], used: 0, of: [NONE; 0x102] };
        let mut most = 0;
        for (value, &w) in weights(kind).iter().enumerate() {
            if w != 0 {
                let n = t.node(value as u32, w as u32);
                t.of[value] = n;
                t.place(n, t.first(), &mut most);
            }
        }
        for value in [END, NEW] {
            let n = t.node(value, 1);
            t.of[value as usize] = n;
            t.insert(n, t.first());
        }
        let mut a = t.first();
        while a != LIST as u16 {
            let b = t.at(a).next;
            if b == LIST as u16 {
                break;
            }
            let n = t.node(0, t.at(a).weight + t.at(b).weight);
            t.at_mut(n).child = a;
            t.at_mut(a).parent = n;
            t.at_mut(b).parent = n;
            t.place(n, t.at(b).next, &mut most);
            a = t.at(b).next;
        }
        t
    }

    fn at(&self, n: u16) -> &Node {
        &self.nodes[n as usize]
    }

    fn at_mut(&mut self, n: u16) -> &mut Node {
        &mut self.nodes[n as usize]
    }

    fn first(&self) -> u16 {
        self.nodes[LIST].next
    }

    /// The next node Storm has; there's always one (`branch` asks first).
    fn node(&mut self, value: u32, weight: u32) -> u16 {
        let n = self.used;
        self.used += 1;
        self.nodes[n] = Node { prev: LIST as u16, next: LIST as u16, value, weight, parent: NONE, child: NONE };
        n as u16
    }

    /// Into the list before `before`.
    fn insert(&mut self, n: u16, before: u16) {
        let p = self.at(before).prev;
        self.at_mut(n).prev = p;
        self.at_mut(n).next = before;
        self.at_mut(p).next = n;
        self.at_mut(before).prev = n;
    }

    fn unlink(&mut self, n: u16) {
        let Node { prev, next, .. } = *self.at(n);
        self.at_mut(prev).next = next;
        self.at_mut(next).prev = prev;
    }

    /// The first from `from` as heavy as `weight` (or the list's end).
    fn as_heavy(&self, mut from: u16, weight: u32) -> u16 {
        while from != LIST as u16 && self.at(from).weight < weight {
            from = self.at(from).next;
        }
        from
    }

    /// A new node by its weight: last when none's heavier so far, else
    /// before the first from `from` as heavy.
    fn place(&mut self, n: u16, from: u16, most: &mut u32) {
        let w = self.at(n).weight;
        if w >= *most {
            *most = w;
            self.insert(n, LIST as u16);
        } else {
            let before = self.as_heavy(from, w);
            self.insert(n, before);
        }
    }

    /// 0x1500e4c0: one more of `n` and of all it's under, each changing
    /// places with the last lighter one.
    fn more(&mut self, mut n: u16) {
        while n != NONE {
            self.at_mut(n).weight = self.at(n).weight.wrapping_add(1);
            let after = self.as_heavy(self.at(n).next, self.at(n).weight);
            let last = self.at(after).prev;
            if last != n {
                self.unlink(last);
                self.insert(last, n);
                self.unlink(n);
                self.insert(n, after);
                let (p, q) = (self.at(n).parent, self.at(last).parent);
                // The root's the heaviest: neither is it.
                if p == NONE || q == NONE {
                    return;
                }
                let qs = self.at(q).child;
                if self.at(p).child == n {
                    self.at_mut(p).child = last;
                }
                if qs == last {
                    self.at_mut(q).child = n;
                }
                self.at_mut(n).parent = q;
                self.at_mut(last).parent = p;
                self.generation = self.generation.wrapping_add(1);
            }
            n = self.at(n).parent;
        }
    }

    /// 0x1500e630: the lightest node made the parent of itself and of a
    /// new byte's, then one more of that. No room (only on bad input: a
    /// byte said new that isn't): Storm's node past the last is over its
    /// list's own links, and the next taken from what's there now, the
    /// lightest's value for a node's address (0: past the count, which is
    /// over it): where it reads then.
    fn branch(&mut self, value: u32) -> Result<(), Fault> {
        let old = self.first();
        let Node { value: v, weight, .. } = *self.at(old);
        if self.used + 2 > NODES {
            return Err(Fault(if v != 0 { v } else { NODES as u32 + 6 }));
        }
        let a = self.node(v, weight);
        self.insert(a, self.first());
        self.at_mut(a).parent = old;
        self.of[v as usize] = a;
        let b = self.node(value, 0);
        self.insert(b, self.first());
        self.at_mut(b).parent = old;
        self.of[value as usize] = b;
        self.at_mut(old).child = b;
        self.more(b);
        Ok(())
    }

    /// A node's code, its first bit the lowest, and how many bits.
    fn code(&self, mut n: u16) -> (u32, u32) {
        let (mut code, mut bits) = (0u32, 0);
        while self.at(n).parent != NONE {
            let p = self.at(n).parent;
            code = code << 1 | (self.at(p).child != n) as u32;
            bits += 1;
            n = p;
        }
        (code, bits)
    }
}

/// Storm's bits in: 32 at first, 16 more when there may be too few, 32
/// when the last is taken; never asked whether there's any input left.
struct Bits {
    at: u32,
    bits: u32,
    n: u32,
}

impl Bits {
    fn more(&mut self, io: &mut Io) -> Result<(), Fault> {
        self.bits |= io.read(self.at, 2)? << self.n;
        self.n += 16;
        self.at = self.at.wrapping_add(2);
        Ok(())
    }

    fn byte(&mut self, io: &mut Io) -> Result<u32, Fault> {
        if self.n <= 8 {
            self.more(io)?;
        }
        let v = self.bits & 0xFF;
        self.bits >>= 8;
        self.n -= 8;
        Ok(v)
    }

    fn bit(&mut self, io: &mut Io) -> Result<u32, Fault> {
        let v = self.bits & 1;
        self.bits >>= 1;
        self.n -= 1;
        if self.n == 0 {
            self.bits = io.read(self.at, 4)?;
            self.at = self.at.wrapping_add(4);
            self.n = 32;
        }
        Ok(v)
    }
}

/// The next value (0x1500df20), by the quick table when its entry is of
/// this generation.
fn value(t: &Tree, quick: &mut [Quick; 0x80], bits: &mut Bits, io: &mut Io) -> Result<u32, Fault> {
    if bits.n <= 7 {
        bits.more(io)?;
    }
    let i = bits.bits & 0x7F;
    let q = quick[i as usize];
    let known = q.generation == t.generation;
    let mut n = if known {
        let take = q.bits.min(7);
        bits.bits >>= take;
        bits.n -= take;
        if q.bits <= 7 {
            return Ok(q.value);
        }
        q.value as u16
    } else {
        t.at(LIST as u16).prev
    };
    let (mut depth, mut seventh) = (0u32, NONE);
    loop {
        n = t.at(n).child;
        if bits.bit(io)? != 0 {
            // The other of the pair: the one after it in the list.
            n = t.at(n).next;
        }
        depth += 1;
        if depth == 7 {
            seventh = n;
        }
        if t.at(n).child == NONE {
            break;
        }
    }
    let v = t.at(n).value;
    if !known {
        if depth > 7 {
            quick[i as usize] = Quick { generation: t.generation, bits: depth, value: seventh as u32 };
        } else {
            for q in quick.iter_mut().skip((i & ((1 << depth) - 1)) as usize).step_by(1 << depth) {
                *q = Quick { generation: t.generation, bits: depth, value: v };
            }
        }
    }
    Ok(v)
}

/// Storm's undoing: till the end's code or the room's full.
pub fn unpack(io: &mut Io) -> Result<(), Fault> {
    if io.room == 0 {
        return Ok(());
    }
    let mut bits = Bits { at: io.src.wrapping_add(4), bits: io.read(io.src, 4)?, n: 32 };
    let mut t = Tree::new(bits.byte(io)? as u8);
    let mut quick = [Quick::default(); 0x80];
    loop {
        let mut v = value(&t, &mut quick, &mut bits, io)?;
        if v == NEW {
            v = bits.byte(io)?;
            t.branch(v)?;
            if !t.adapts {
                t.more(t.of[v as usize]);
            }
        }
        if v == END {
            return Ok(());
        }
        io.put(&[v as u8]);
        if io.out.len() == io.room {
            return Ok(());
        }
        if t.adapts {
            t.more(t.of[v as usize]);
        }
    }
}

/// Storm's packing of `input` by the type into as much as `room`: what's
/// written (as many as it says it made; what doesn't fit dropped).
pub fn pack(input: &[u8], room: usize, kind: u8) -> Vec<u8> {
    let mut t = Tree::new(kind);
    let mut out = Vec::with_capacity(room);
    let (mut bits, mut n) = (0u32, 0u32);
    let mut put = |v: u32, more: u32| {
        bits |= v.wrapping_shl(n);
        n += more;
        while n >= 8 {
            if out.len() < room {
                out.push(bits as u8);
            }
            bits >>= 8;
            n -= 8;
        }
        (bits, n)
    };
    put(kind as u32, 8);
    for &b in input {
        let known = t.of[b as usize];
        if known == NONE {
            let (code, len) = t.code(t.of[NEW as usize]);
            put(code, len);
            put(b as u32, 8);
            // At most a branch a byte: there's room.
            let _ = t.branch(b as u32);
            if !t.adapts {
                t.more(t.of[b as usize]);
            }
        } else {
            let (code, len) = t.code(known);
            put(code, len);
        }
        if t.adapts {
            t.more(t.of[b as usize]);
        }
    }
    let (code, len) = t.code(t.of[END as usize]);
    let (bits, n) = put(code, len);
    if n != 0 && out.len() < room {
        out.push(bits as u8);
    }
    out
}
