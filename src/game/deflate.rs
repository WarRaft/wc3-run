//! Storm's zlib packing (1.26a: zlib 1.1.4's deflate at 0x1503a240..,
//! called by SComp's method 2 at 0x1500d790) in Rust: zlib's own steps
//! (deflate.c, trees.c: the lazy and the fast matcher, the hash chains,
//! the trees and when a block is stored), windowBits 15, memLevel 8,
//! the default strategy: a zlib stream, the same bytes as Storm's (and as
//! any classic zlib's: 1.2's deflate makes the same of the same input;
//! miniz, zlib-ng don't).

const MIN_MATCH: usize = 3;
const MAX_MATCH: usize = 258;
const MIN_LOOKAHEAD: usize = MAX_MATCH + MIN_MATCH + 1;
const W_BITS: usize = 15;
const W_SIZE: usize = 1 << W_BITS;
const W_MASK: usize = W_SIZE - 1;
const MAX_DIST: usize = W_SIZE - MIN_LOOKAHEAD;
const HASH_BITS: usize = 8 + 7;
const HASH_SIZE: usize = 1 << HASH_BITS;
const HASH_MASK: usize = HASH_SIZE - 1;
const HASH_SHIFT: usize = (HASH_BITS + MIN_MATCH - 1) / MIN_MATCH;
const LIT_BUFSIZE: usize = 1 << (8 + 6);
const TOO_FAR: usize = 4096;

const LENGTH_CODES: usize = 29;
const LITERALS: usize = 256;
const L_CODES: usize = LITERALS + 1 + LENGTH_CODES;
const D_CODES: usize = 30;
const BL_CODES: usize = 19;
const HEAP_SIZE: usize = 2 * L_CODES + 1;
const MAX_BITS: usize = 15;
const MAX_BL_BITS: usize = 7;
const END_BLOCK: usize = 256;
const REP_3_6: usize = 16;
const REPZ_3_10: usize = 17;
const REPZ_11_138: usize = 18;

const EXTRA_LBITS: [u8; LENGTH_CODES] = [0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0];
const EXTRA_DBITS: [u8; D_CODES] = [0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13, 13];
const EXTRA_BLBITS: [u8; BL_CODES] = [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2, 3, 7];
const BL_ORDER: [usize; BL_CODES] = [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15];

/// zlib's configuration table: good, lazy, nice, chain; fast or not.
const CONFIG: [(usize, usize, usize, usize, bool); 10] = [
    (0, 0, 0, 0, false),
    (4, 4, 8, 4, true),
    (4, 5, 16, 8, true),
    (4, 6, 32, 32, true),
    (4, 4, 16, 16, false),
    (8, 16, 32, 32, false),
    (8, 16, 128, 128, false),
    (8, 32, 128, 256, false),
    (32, 128, 258, 1024, false),
    (32, 258, 258, 4096, false),
];

/// trees.c's static tables (tr_static_init).
struct Static {
    length_code: [u8; 256],
    dist_code: [u8; 512],
    base_length: [u16; LENGTH_CODES],
    base_dist: [u16; D_CODES],
    ltree_code: [u16; L_CODES + 2],
    ltree_len: [u16; L_CODES + 2],
    dtree_code: [u16; D_CODES],
    dtree_len: [u16; D_CODES],
}

fn bi_reverse(mut code: u32, len: usize) -> u16 {
    let mut res = 0u32;
    for _ in 0..len {
        res = (res << 1) | (code & 1);
        code >>= 1;
    }
    res as u16
}

fn static_tables() -> Static {
    let mut s = Static {
        length_code: [0; 256],
        dist_code: [0; 512],
        base_length: [0; LENGTH_CODES],
        base_dist: [0; D_CODES],
        ltree_code: [0; L_CODES + 2],
        ltree_len: [0; L_CODES + 2],
        dtree_code: [0; D_CODES],
        dtree_len: [0; D_CODES],
    };
    let mut length = 0usize;
    for code in 0..LENGTH_CODES - 1 {
        s.base_length[code] = length as u16;
        for _ in 0..1 << EXTRA_LBITS[code] {
            s.length_code[length] = code as u8;
            length += 1;
        }
    }
    s.length_code[length - 1] = (LENGTH_CODES - 1) as u8;
    let mut dist = 0usize;
    for code in 0..16 {
        s.base_dist[code] = dist as u16;
        for _ in 0..1 << EXTRA_DBITS[code] {
            s.dist_code[dist] = code as u8;
            dist += 1;
        }
    }
    dist >>= 7;
    for code in 16..D_CODES {
        s.base_dist[code] = (dist << 7) as u16;
        for _ in 0..1 << (EXTRA_DBITS[code] - 7) {
            s.dist_code[256 + dist] = code as u8;
            dist += 1;
        }
    }
    let mut bl_count = [0u16; MAX_BITS + 1];
    for (range, bits) in [(0..144, 8), (144..256, 9), (256..280, 7), (280..288, 8)] {
        for n in range {
            s.ltree_len[n] = bits;
            bl_count[bits as usize] += 1;
        }
    }
    let codes = next_codes(&bl_count);
    let mut next = codes;
    for n in 0..L_CODES + 2 {
        let len = s.ltree_len[n] as usize;
        s.ltree_code[n] = bi_reverse(next[len] as u32, len);
        next[len] = next[len].wrapping_add(1);
    }
    for n in 0..D_CODES {
        s.dtree_len[n] = 5;
        s.dtree_code[n] = bi_reverse(n as u32, 5);
    }
    s
}

fn next_codes(bl_count: &[u16; MAX_BITS + 1]) -> [u16; MAX_BITS + 1] {
    let mut next = [0u16; MAX_BITS + 1];
    let mut code = 0u16;
    for bits in 1..=MAX_BITS {
        code = code.wrapping_add(bl_count[bits - 1]) << 1;
        next[bits] = code;
    }
    next
}

/// A tree as trees.c keeps it: `fc` Freq then Code, `dl` Dad then Len.
struct Tree {
    fc: Vec<u16>,
    dl: Vec<u16>,
    max_code: i32,
}

impl Tree {
    fn new(n: usize) -> Tree {
        Tree { fc: vec![0; n], dl: vec![0; n], max_code: 0 }
    }
}

#[derive(Clone, Copy)]
enum Kind {
    L,
    D,
    Bl,
}

struct Deflate<'a> {
    st: Static,
    input: &'a [u8],
    read: usize,
    window: Vec<u8>,
    prev: Vec<u16>,
    head: Vec<u16>,
    ins_h: usize,
    block_start: i64,
    match_length: usize,
    prev_match: usize,
    match_available: bool,
    strstart: usize,
    match_start: usize,
    lookahead: usize,
    prev_length: usize,
    max_chain: usize,
    max_lazy: usize,
    good_match: usize,
    nice_match: usize,
    ltree: Tree,
    dtree: Tree,
    bltree: Tree,
    bl_count: [u16; MAX_BITS + 1],
    heap: [i32; HEAP_SIZE],
    heap_len: usize,
    heap_max: usize,
    depth: [u8; HEAP_SIZE],
    l_buf: Vec<u8>,
    d_buf: Vec<u16>,
    last_lit: usize,
    opt_len: u32,
    static_len: u32,
    out: Vec<u8>,
    bit_buf: u64,
    bit_count: u32,
}

impl Deflate<'_> {
    fn update_hash(&mut self, c: u8) {
        self.ins_h = ((self.ins_h << HASH_SHIFT) ^ c as usize) & HASH_MASK;
    }

    fn insert_string(&mut self, at: usize) -> usize {
        self.update_hash(self.window[at + MIN_MATCH - 1]);
        let head = self.head[self.ins_h];
        self.prev[at & W_MASK] = head;
        self.head[self.ins_h] = at as u16;
        head as usize
    }

    fn fill_window(&mut self) {
        loop {
            let mut more = 2 * W_SIZE - self.lookahead - self.strstart;
            if self.strstart >= W_SIZE + MAX_DIST {
                self.window.copy_within(W_SIZE..2 * W_SIZE, 0);
                self.match_start = self.match_start.wrapping_sub(W_SIZE);
                self.strstart -= W_SIZE;
                self.block_start -= W_SIZE as i64;
                for m in self.head.iter_mut().chain(self.prev.iter_mut()) {
                    *m = if *m as usize >= W_SIZE { *m - W_SIZE as u16 } else { 0 };
                }
                more += W_SIZE;
            }
            if self.read == self.input.len() {
                return;
            }
            let n = more.min(self.input.len() - self.read);
            let at = self.strstart + self.lookahead;
            self.window[at..at + n].copy_from_slice(&self.input[self.read..self.read + n]);
            self.read += n;
            self.lookahead += n;
            if self.lookahead >= MIN_MATCH {
                self.ins_h = self.window[self.strstart] as usize;
                self.update_hash(self.window[self.strstart + 1]);
            }
            if self.lookahead >= MIN_LOOKAHEAD || self.read == self.input.len() {
                return;
            }
        }
    }

    fn longest_match(&mut self, mut cur: usize) -> usize {
        let mut chain = self.max_chain;
        let scan = self.strstart;
        let mut best = self.prev_length;
        let mut nice = self.nice_match;
        let limit = self.strstart.saturating_sub(MAX_DIST);
        let w = &self.window;
        let mut end1 = w[scan + best - 1];
        let mut end = w[scan + best];
        if self.prev_length >= self.good_match {
            chain >>= 2;
        }
        if nice > self.lookahead {
            nice = self.lookahead;
        }
        let mut start = self.match_start;
        loop {
            let m = cur;
            if !(w[m + best] != end || w[m + best - 1] != end1 || w[m] != w[scan] || w[m + 1] != w[scan + 1]) {
                // scan[2] and match[2] are equal when the hash and the
                // first two are: zlib doesn't compare them.
                let mut len = 3;
                while len < MAX_MATCH && w[scan + len] == w[m + len] {
                    len += 1;
                }
                if len > best {
                    start = cur;
                    best = len;
                    if len >= nice {
                        break;
                    }
                    end1 = w[scan + best - 1];
                    end = w[scan + best];
                }
            }
            cur = self.prev[cur & W_MASK] as usize;
            if cur <= limit {
                break;
            }
            chain -= 1;
            if chain == 0 {
                break;
            }
        }
        self.match_start = start;
        best.min(self.lookahead)
    }

    fn tally(&mut self, dist: usize, lc: usize) -> bool {
        self.d_buf[self.last_lit] = dist as u16;
        self.l_buf[self.last_lit] = lc as u8;
        self.last_lit += 1;
        if dist == 0 {
            self.ltree.fc[lc] += 1;
        } else {
            let d = dist - 1;
            self.ltree.fc[self.st.length_code[lc] as usize + LITERALS + 1] += 1;
            let c = self.d_code(d);
            self.dtree.fc[c] += 1;
        }
        self.last_lit == LIT_BUFSIZE - 1
    }

    fn d_code(&self, d: usize) -> usize {
        if d < 256 { self.st.dist_code[d] as usize } else { self.st.dist_code[256 + (d >> 7)] as usize }
    }

    fn flush_block(&mut self, eof: bool) {
        let start = self.block_start;
        let len = (self.strstart as i64 - start) as usize;
        self.tr_flush_block(if start >= 0 { Some(start as usize) } else { None }, len, eof);
        self.block_start = self.strstart as i64;
    }

    fn deflate_fast(&mut self) {
        loop {
            if self.lookahead < MIN_LOOKAHEAD {
                self.fill_window();
                if self.lookahead == 0 {
                    break;
                }
            }
            let mut hash_head = 0;
            if self.lookahead >= MIN_MATCH {
                hash_head = self.insert_string(self.strstart);
            }
            if hash_head != 0 && self.strstart - hash_head <= MAX_DIST {
                self.match_length = self.longest_match(hash_head);
            }
            let bflush;
            if self.match_length >= MIN_MATCH {
                bflush = self.tally(self.strstart - self.match_start, self.match_length - MIN_MATCH);
                self.lookahead -= self.match_length;
                if self.match_length <= self.max_lazy && self.lookahead >= MIN_MATCH {
                    self.match_length -= 1;
                    loop {
                        self.strstart += 1;
                        self.insert_string(self.strstart);
                        self.match_length -= 1;
                        if self.match_length == 0 {
                            break;
                        }
                    }
                    self.strstart += 1;
                } else {
                    self.strstart += self.match_length;
                    self.match_length = 0;
                    self.ins_h = self.window[self.strstart] as usize;
                    self.update_hash(self.window[self.strstart + 1]);
                }
            } else {
                bflush = self.tally(0, self.window[self.strstart] as usize);
                self.lookahead -= 1;
                self.strstart += 1;
            }
            if bflush {
                self.flush_block(false);
            }
        }
        self.flush_block(true);
    }

    fn deflate_slow(&mut self) {
        loop {
            if self.lookahead < MIN_LOOKAHEAD {
                self.fill_window();
                if self.lookahead == 0 {
                    break;
                }
            }
            let mut hash_head = 0;
            if self.lookahead >= MIN_MATCH {
                hash_head = self.insert_string(self.strstart);
            }
            self.prev_length = self.match_length;
            self.prev_match = self.match_start;
            self.match_length = MIN_MATCH - 1;
            if hash_head != 0 && self.prev_length < self.max_lazy && self.strstart - hash_head <= MAX_DIST {
                self.match_length = self.longest_match(hash_head);
                if self.match_length <= 5 && self.match_length == MIN_MATCH && self.strstart - self.match_start > TOO_FAR {
                    self.match_length = MIN_MATCH - 1;
                }
            }
            if self.prev_length >= MIN_MATCH && self.match_length <= self.prev_length {
                let max_insert = self.strstart + self.lookahead - MIN_MATCH;
                let bflush = self.tally(self.strstart - 1 - self.prev_match, self.prev_length - MIN_MATCH);
                self.lookahead -= self.prev_length - 1;
                self.prev_length -= 2;
                loop {
                    self.strstart += 1;
                    if self.strstart <= max_insert {
                        self.insert_string(self.strstart);
                    }
                    self.prev_length -= 1;
                    if self.prev_length == 0 {
                        break;
                    }
                }
                self.match_available = false;
                self.match_length = MIN_MATCH - 1;
                self.strstart += 1;
                if bflush {
                    self.flush_block(false);
                }
            } else if self.match_available {
                if self.tally(0, self.window[self.strstart - 1] as usize) {
                    self.flush_block(false);
                }
                self.strstart += 1;
                self.lookahead -= 1;
            } else {
                self.match_available = true;
                self.strstart += 1;
                self.lookahead -= 1;
            }
        }
        if self.match_available {
            self.tally(0, self.window[self.strstart - 1] as usize);
            self.match_available = false;
        }
        self.flush_block(true);
    }

    fn tree(&mut self, k: Kind) -> &mut Tree {
        match k {
            Kind::L => &mut self.ltree,
            Kind::D => &mut self.dtree,
            Kind::Bl => &mut self.bltree,
        }
    }

    /// The static tree's lengths, the extra bits, their base, elems, max length.
    fn desc(&self, k: Kind) -> (Option<&[u16]>, &'static [u8], usize, usize, usize) {
        match k {
            Kind::L => (Some(&self.st.ltree_len[..]), &EXTRA_LBITS, LITERALS + 1, L_CODES, MAX_BITS),
            Kind::D => (Some(&self.st.dtree_len[..]), &EXTRA_DBITS, 0, D_CODES, MAX_BITS),
            Kind::Bl => (None, &EXTRA_BLBITS, 0, BL_CODES, MAX_BL_BITS),
        }
    }

    fn smaller(t: &Tree, depth: &[u8], n: usize, m: usize) -> bool {
        t.fc[n] < t.fc[m] || (t.fc[n] == t.fc[m] && depth[n] <= depth[m])
    }

    fn pqdownheap(&mut self, k: Kind, mut i: usize) {
        let v = self.heap[i];
        let mut j = i << 1;
        while j <= self.heap_len {
            let t = match k {
                Kind::L => &self.ltree,
                Kind::D => &self.dtree,
                Kind::Bl => &self.bltree,
            };
            let (heap, depth) = (&self.heap, &self.depth[..]);
            if j < self.heap_len && Self::smaller(t, depth, heap[j + 1] as usize, heap[j] as usize) {
                j += 1;
            }
            if Self::smaller(t, depth, v as usize, heap[j] as usize) {
                break;
            }
            self.heap[i] = self.heap[j];
            i = j;
            j <<= 1;
        }
        self.heap[i] = v;
    }

    fn build_tree(&mut self, k: Kind) {
        let (stree, _, _, elems, _) = self.desc(k);
        let stree: Option<Vec<u16>> = stree.map(|s| s.to_vec());
        self.heap_len = 0;
        self.heap_max = HEAP_SIZE;
        let mut max_code: i32 = -1;
        for n in 0..elems {
            if self.tree(k).fc[n] != 0 {
                self.heap_len += 1;
                self.heap[self.heap_len] = n as i32;
                max_code = n as i32;
                self.depth[n] = 0;
            } else {
                self.tree(k).dl[n] = 0;
            }
        }
        while self.heap_len < 2 {
            let node = if max_code < 2 {
                max_code += 1;
                max_code
            } else {
                0
            } as usize;
            self.heap_len += 1;
            self.heap[self.heap_len] = node as i32;
            self.tree(k).fc[node] = 1;
            self.depth[node] = 0;
            self.opt_len = self.opt_len.wrapping_sub(1);
            if let Some(s) = &stree {
                self.static_len = self.static_len.wrapping_sub(s[node] as u32);
            }
        }
        self.tree(k).max_code = max_code;
        let mut n = self.heap_len / 2;
        while n >= 1 {
            self.pqdownheap(k, n);
            n -= 1;
        }
        let mut node = elems;
        loop {
            let n = self.heap[1] as usize;
            self.heap[1] = self.heap[self.heap_len];
            self.heap_len -= 1;
            self.pqdownheap(k, 1);
            let m = self.heap[1] as usize;
            self.heap_max -= 1;
            self.heap[self.heap_max] = n as i32;
            self.heap_max -= 1;
            self.heap[self.heap_max] = m as i32;
            let d = self.depth[n].max(self.depth[m]) + 1;
            let t = self.tree(k);
            t.fc[node] = t.fc[n].wrapping_add(t.fc[m]);
            t.dl[n] = node as u16;
            t.dl[m] = node as u16;
            self.depth[node] = d;
            self.heap[1] = node as i32;
            node += 1;
            self.pqdownheap(k, 1);
            if self.heap_len < 2 {
                break;
            }
        }
        self.heap_max -= 1;
        self.heap[self.heap_max] = self.heap[1];
        self.gen_bitlen(k, stree.as_deref());
        let bl_count = self.bl_count;
        let t = self.tree(k);
        let mut next = next_codes(&bl_count);
        for n in 0..=t.max_code as usize {
            let len = t.dl[n] as usize;
            if len == 0 {
                continue;
            }
            t.fc[n] = bi_reverse(next[len] as u32, len);
            next[len] = next[len].wrapping_add(1);
        }
    }

    fn gen_bitlen(&mut self, k: Kind, stree: Option<&[u16]>) {
        let (_, extra, base, _, max_length) = self.desc(k);
        let max_code = self.tree(k).max_code;
        self.bl_count = [0; MAX_BITS + 1];
        let root = self.heap[self.heap_max] as usize;
        self.tree(k).dl[root] = 0;
        let mut overflow = 0i32;
        let mut h = self.heap_max + 1;
        while h < HEAP_SIZE {
            let n = self.heap[h] as usize;
            let t = self.tree(k);
            let mut bits = t.dl[t.dl[n] as usize] as usize + 1;
            if bits > max_length {
                bits = max_length;
                overflow += 1;
            }
            t.dl[n] = bits as u16;
            let f = t.fc[n] as u32;
            h += 1;
            if n as i32 > max_code {
                continue;
            }
            self.bl_count[bits] += 1;
            let xbits = if n >= base { extra[n - base] as u32 } else { 0 };
            self.opt_len = self.opt_len.wrapping_add(f.wrapping_mul(bits as u32 + xbits));
            if let Some(s) = stree {
                self.static_len = self.static_len.wrapping_add(f.wrapping_mul(s[n] as u32 + xbits));
            }
        }
        if overflow == 0 {
            return;
        }
        loop {
            let mut bits = max_length - 1;
            while self.bl_count[bits] == 0 {
                bits -= 1;
            }
            self.bl_count[bits] -= 1;
            self.bl_count[bits + 1] += 2;
            self.bl_count[max_length] -= 1;
            overflow -= 2;
            if overflow <= 0 {
                break;
            }
        }
        h = HEAP_SIZE;
        for bits in (1..=max_length).rev() {
            let mut n = self.bl_count[bits];
            while n != 0 {
                h -= 1;
                let m = self.heap[h] as usize;
                if m as i32 > max_code {
                    continue;
                }
                let t = self.tree(k);
                if t.dl[m] as usize != bits {
                    let add = (bits as i64 - t.dl[m] as i64) * t.fc[m] as i64;
                    t.dl[m] = bits as u16;
                    self.opt_len = self.opt_len.wrapping_add(add as u32);
                }
                n -= 1;
            }
        }
    }

    fn scan_tree(&mut self, k: Kind) {
        let max_code = self.tree(k).max_code as usize;
        let mut prevlen: i32 = -1;
        let mut nextlen = self.tree(k).dl[0] as i32;
        let mut count = 0;
        let (mut max_count, mut min_count) = (7, 4);
        if nextlen == 0 {
            (max_count, min_count) = (138, 3);
        }
        self.tree(k).dl[max_code + 1] = 0xFFFF;
        for n in 0..=max_code {
            let curlen = nextlen;
            nextlen = self.tree(k).dl[n + 1] as i32;
            count += 1;
            if count < max_count && curlen == nextlen {
                continue;
            } else if count < min_count {
                self.bltree.fc[curlen as usize] += count as u16;
            } else if curlen != 0 {
                if curlen != prevlen {
                    self.bltree.fc[curlen as usize] += 1;
                }
                self.bltree.fc[REP_3_6] += 1;
            } else if count <= 10 {
                self.bltree.fc[REPZ_3_10] += 1;
            } else {
                self.bltree.fc[REPZ_11_138] += 1;
            }
            count = 0;
            prevlen = curlen;
            (max_count, min_count) = if nextlen == 0 {
                (138, 3)
            } else if curlen == nextlen {
                (6, 3)
            } else {
                (7, 4)
            };
        }
    }

    fn send_tree(&mut self, k: Kind, max_code: usize) {
        let mut prevlen: i32 = -1;
        let mut nextlen = self.tree(k).dl[0] as i32;
        let mut count = 0;
        let (mut max_count, mut min_count) = (7, 4);
        if nextlen == 0 {
            (max_count, min_count) = (138, 3);
        }
        for n in 0..=max_code {
            let curlen = nextlen;
            nextlen = self.tree(k).dl[n + 1] as i32;
            count += 1;
            if count < max_count && curlen == nextlen {
                continue;
            } else if count < min_count {
                for _ in 0..count {
                    self.send_bl(curlen as usize);
                }
            } else if curlen != 0 {
                if curlen != prevlen {
                    self.send_bl(curlen as usize);
                    count -= 1;
                }
                self.send_bl(REP_3_6);
                self.send_bits(count - 3, 2);
            } else if count <= 10 {
                self.send_bl(REPZ_3_10);
                self.send_bits(count - 3, 3);
            } else {
                self.send_bl(REPZ_11_138);
                self.send_bits(count - 11, 7);
            }
            count = 0;
            prevlen = curlen;
            (max_count, min_count) = if nextlen == 0 {
                (138, 3)
            } else if curlen == nextlen {
                (6, 3)
            } else {
                (7, 4)
            };
        }
    }

    fn send_bl(&mut self, c: usize) {
        self.send_bits(self.bltree.fc[c] as u32, self.bltree.dl[c] as u32);
    }

    fn send_bits(&mut self, value: u32, len: u32) {
        self.bit_buf |= (value as u64) << self.bit_count;
        self.bit_count += len;
        while self.bit_count >= 8 {
            self.out.push(self.bit_buf as u8);
            self.bit_buf >>= 8;
            self.bit_count -= 8;
        }
    }

    fn windup(&mut self) {
        if self.bit_count > 0 {
            self.out.push(self.bit_buf as u8);
        }
        self.bit_buf = 0;
        self.bit_count = 0;
    }

    fn compress_block(&mut self, fixed: bool) {
        for i in 0..self.last_lit {
            let dist = self.d_buf[i] as usize;
            let mut lc = self.l_buf[i] as usize;
            let (lcode, llen) = |n: usize, s: &Self| -> (u32, u32) {
                if fixed { (s.st.ltree_code[n] as u32, s.st.ltree_len[n] as u32) } else { (s.ltree.fc[n] as u32, s.ltree.dl[n] as u32) }
            }(if dist == 0 { lc } else { self.st.length_code[lc] as usize + LITERALS + 1 }, self);
            self.send_bits(lcode, llen);
            if dist != 0 {
                let code = self.st.length_code[lc] as usize;
                let extra = EXTRA_LBITS[code] as u32;
                if extra != 0 {
                    lc -= self.st.base_length[code] as usize;
                    self.send_bits(lc as u32, extra);
                }
                let mut d = dist - 1;
                let code = self.d_code(d);
                let (c, l) = if fixed {
                    (self.st.dtree_code[code] as u32, self.st.dtree_len[code] as u32)
                } else {
                    (self.dtree.fc[code] as u32, self.dtree.dl[code] as u32)
                };
                self.send_bits(c, l);
                let extra = EXTRA_DBITS[code] as u32;
                if extra != 0 {
                    d -= self.st.base_dist[code] as usize;
                    self.send_bits(d as u32, extra);
                }
            }
        }
        let (c, l) = if fixed {
            (self.st.ltree_code[END_BLOCK] as u32, self.st.ltree_len[END_BLOCK] as u32)
        } else {
            (self.ltree.fc[END_BLOCK] as u32, self.ltree.dl[END_BLOCK] as u32)
        };
        self.send_bits(c, l);
    }

    fn tr_flush_block(&mut self, buf: Option<usize>, stored_len: usize, eof: bool) {
        self.build_tree(Kind::L);
        self.build_tree(Kind::D);
        self.scan_tree(Kind::L);
        self.scan_tree(Kind::D);
        self.build_tree(Kind::Bl);
        let mut max_blindex = BL_CODES - 1;
        while max_blindex >= 3 {
            if self.bltree.dl[BL_ORDER[max_blindex]] != 0 {
                break;
            }
            max_blindex -= 1;
        }
        self.opt_len = self.opt_len.wrapping_add(3 * (max_blindex as u32 + 1) + 5 + 5 + 4);
        let mut opt_lenb = self.opt_len.wrapping_add(3 + 7) >> 3;
        let static_lenb = self.static_len.wrapping_add(3 + 7) >> 3;
        if static_lenb <= opt_lenb {
            opt_lenb = static_lenb;
        }
        let eofb = eof as u32;
        if stored_len as u32 + 4 <= opt_lenb && buf.is_some() {
            self.send_bits(eofb, 3);
            self.windup();
            self.out.extend_from_slice(&(stored_len as u16).to_le_bytes());
            self.out.extend_from_slice(&(!(stored_len as u16)).to_le_bytes());
            let at = buf.unwrap();
            let bytes = self.window[at..at + stored_len].to_vec();
            self.out.extend_from_slice(&bytes);
        } else if static_lenb == opt_lenb {
            self.send_bits((1 << 1) + eofb, 3);
            self.compress_block(true);
        } else {
            self.send_bits((2 << 1) + eofb, 3);
            let (lcodes, dcodes, blcodes) = (self.ltree.max_code as u32 + 1, self.dtree.max_code as u32 + 1, max_blindex + 1);
            self.send_bits(lcodes - 257, 5);
            self.send_bits(dcodes - 1, 5);
            self.send_bits(blcodes as u32 - 4, 4);
            for &o in &BL_ORDER[..blcodes] {
                self.send_bits(self.bltree.dl[o] as u32, 3);
            }
            self.send_tree(Kind::L, lcodes as usize - 1);
            self.send_tree(Kind::D, dcodes as usize - 1);
            self.compress_block(false);
        }
        self.init_block();
        if eof {
            self.windup();
        }
    }

    fn init_block(&mut self) {
        self.ltree.fc[..L_CODES].fill(0);
        self.dtree.fc[..D_CODES].fill(0);
        self.bltree.fc[..BL_CODES].fill(0);
        self.ltree.fc[END_BLOCK] = 1;
        self.opt_len = 0;
        self.static_len = 0;
        self.last_lit = 0;
    }
}

pub fn adler32(data: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for chunk in data.chunks(5552) {
        for &x in chunk {
            a += x as u32;
            b += a;
        }
        a %= 65521;
        b %= 65521;
    }
    (b << 16) | a
}

/// zlib's compress2 of `input` at `level` (1-9; -1 the default, 6): the
/// whole zlib stream.
pub fn compress(input: &[u8], level: i32) -> Vec<u8> {
    let level = if level < 0 { 6 } else { level.clamp(1, 9) as usize };
    let (good, lazy, nice, chain, fast) = CONFIG[level];
    let mut d = Deflate {
        st: static_tables(),
        input,
        read: 0,
        window: vec![0; 2 * W_SIZE + MAX_MATCH],
        prev: vec![0; W_SIZE],
        head: vec![0; HASH_SIZE],
        ins_h: 0,
        block_start: 0,
        match_length: MIN_MATCH - 1,
        prev_match: 0,
        match_available: false,
        strstart: 0,
        match_start: 0,
        lookahead: 0,
        prev_length: MIN_MATCH - 1,
        max_chain: chain,
        max_lazy: lazy,
        good_match: good,
        nice_match: nice,
        ltree: Tree::new(HEAP_SIZE),
        dtree: Tree::new(2 * D_CODES + 1),
        bltree: Tree::new(2 * BL_CODES + 1),
        bl_count: [0; MAX_BITS + 1],
        heap: [0; HEAP_SIZE],
        heap_len: 0,
        heap_max: 0,
        depth: [0; HEAP_SIZE],
        l_buf: vec![0; LIT_BUFSIZE],
        d_buf: vec![0; LIT_BUFSIZE],
        last_lit: 0,
        opt_len: 0,
        static_len: 0,
        out: Vec::new(),
        bit_buf: 0,
        bit_count: 0,
    };
    // 1.1.4's (1.2's differ at 2, 3, 5): (level - 1) >> 1, at most 3.
    let flags = ((level as u32 - 1) >> 1).min(3);
    let mut header = (8 + ((W_BITS as u32 - 8) << 4)) << 8 | flags << 6;
    header += 31 - header % 31;
    d.out.extend_from_slice(&(header as u16).to_be_bytes());
    d.init_block();
    if fast {
        d.deflate_fast();
    } else {
        d.deflate_slow();
    }
    let mut out = d.out;
    out.extend_from_slice(&adler32(input).to_be_bytes());
    out
}
