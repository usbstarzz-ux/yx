use super::*;
use crate::mac::appkit::ui::now;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Device,
    Bar,
    Host,
    Image,
    Window,
    Large,
}

pub struct Block {
    mem: Handle,
    pub buffer: Handle,
    pub addr: u64,
    pub map: usize,
    size: u64,
    alone: bool,
    empty_since: f64,
}

pub struct Room {
    pub budget: u64,
    used: u64,
}

pub fn room() -> Option<Room> {
    static LIMIT: OnceLock<u64> = OnceLock::new();
    let limit = *LIMIT.get_or_init(|| {
        let limit = std::env::var("YX_CARD_MEMORY").ok();
        let megabytes: Option<u64> = limit.and_then(|limit| limit.parse().ok());
        megabytes.map_or(u64::MAX, |megabytes| megabytes << 20)
    });
    if !gpu().has.budget {
        return None;
    }
    let mut about = vk::PhysicalDeviceMemoryBudgetPropertiesEXT::default();
    let mut memory = vk::PhysicalDeviceMemoryProperties2 {
        next: &raw mut about as usize,
        ..Default::default()
    };
    unsafe { vk::GetPhysicalDeviceMemoryProperties2(gpu().phys, &mut memory) };
    let heaps = &memory.p.heaps[..memory.p.heap_count as usize];
    let own = (0..heaps.len()).filter(|heap| heaps[*heap].flags & 1 != 0);
    let largest = own.max_by_key(|heap| heaps[*heap].size)?;
    let budget = about.budget[largest].min(limit);
    (budget > 0).then_some(Room {
        budget,
        used: about.used[largest],
    })
}

const FEWEST_FOR_TARGETS: u64 = 64 << 20;
const MOST_FOR_TARGETS: u64 = 256 << 20;

fn kept_for_targets(budget: u64) -> u64 {
    (budget / 8).clamp(FEWEST_FOR_TARGETS, MOST_FOR_TARGETS)
}

fn only_targets_fit(more: u64) -> bool {
    room().is_some_and(|room| room.used + more + kept_for_targets(room.budget) > room.budget)
}

fn under_pressure() -> bool {
    only_targets_fit(0)
}

impl Block {
    unsafe fn destroy(self) {
        if self.buffer != 0 {
            vk::DestroyBuffer(gpu().dev, self.buffer, 0);
        }
        vk::FreeMemory(gpu().dev, self.mem, 0);
    }
}

#[derive(Clone, Copy)]
pub struct Alloc {
    pub block: *const Block,
    pub off: u64,
    pub size: u64,
    kind: Kind,
    piece: u32,
}

unsafe impl Send for Alloc {}

impl Default for Alloc {
    fn default() -> Self {
        Alloc {
            block: std::ptr::null(),
            off: 0,
            size: 0,
            kind: Kind::Device,
            piece: NO,
        }
    }
}

impl Alloc {
    pub unsafe fn block_of(&self) -> &'static Block {
        &*self.block
    }

    pub unsafe fn addr(&self) -> u64 {
        self.block_of().addr + self.off
    }

    pub unsafe fn map(&self) -> usize {
        let map = self.block_of().map;
        if map == 0 {
            0
        } else {
            map + self.off as usize
        }
    }
}

const NO: u32 = !0;
const UNIT: u64 = 256;
const BINS: usize = 248;
const LARGE: u64 = 1 << 20;
const KEPT_EMPTY: f64 = 1.0;

#[derive(Clone, Copy)]
struct Piece {
    block: usize,
    memory_type: u32,
    off: u32,
    count: u32,
    prev: u32,
    next: u32,
    up: u32,
    down: u32,
    free: bool,
}

pub struct Pool {
    kind: Kind,
    types: Vec<u32>,
    blocks: Vec<Option<Box<Block>>>,
    pieces: Vec<Piece>,
    spare: Vec<u32>,
    bins: [u32; BINS],
    used: [u64; 4],
    total: u64,
}

unsafe impl Send for Pool {}

static USED: AtomicU64 = AtomicU64::new(0);

pub fn used() -> u64 {
    USED.load(Relaxed)
}

fn bin(count: u32) -> usize {
    if count < 8 {
        return count as usize;
    }
    let f = 31 - count.leading_zeros();
    (f as usize - 2) * 8 + (count >> (f - 3) & 7) as usize
}

impl Pool {
    pub fn new(kind: Kind, types: Vec<u32>) -> Pool {
        Pool {
            kind,
            types,
            blocks: vec![],
            pieces: vec![],
            spare: vec![],
            bins: [NO; BINS],
            used: [0; 4],
            total: 0,
        }
    }

    fn piece(&mut self, piece: Piece) -> u32 {
        if let Some(i) = self.spare.pop() {
            self.pieces[i as usize] = piece;
            return i;
        }
        self.pieces.push(piece);
        self.pieces.len() as u32 - 1
    }

    fn link(&mut self, i: u32) {
        let b = bin(self.pieces[i as usize].count);
        let h = self.bins[b];
        let piece = &mut self.pieces[i as usize];
        piece.free = true;
        piece.up = NO;
        piece.down = h;
        if h != NO {
            self.pieces[h as usize].up = i;
        }
        self.bins[b] = i;
        self.used[b / 64] |= 1 << (b % 64);
    }

    fn unlink(&mut self, i: u32) {
        let piece = self.pieces[i as usize];
        self.pieces[i as usize].free = false;
        if piece.down != NO {
            self.pieces[piece.down as usize].up = piece.up;
        }
        if piece.up != NO {
            self.pieces[piece.up as usize].down = piece.down;
        } else {
            let b = bin(piece.count);
            self.bins[b] = piece.down;
            if piece.down == NO {
                self.used[b / 64] &= !(1 << (b % 64));
            }
        }
    }

    fn fits(&self, i: u32, count: u32, al: u32, types: u32) -> bool {
        let piece = &self.pieces[i as usize];
        types >> piece.memory_type & 1 != 0
            && (piece.off.next_multiple_of(al) - piece.off)
                .checked_add(count)
                .is_some_and(|t| t <= piece.count)
    }

    fn find(&self, count: u32, al: u32, types: u32) -> Option<u32> {
        let mut b = bin(count);

        while b < BINS {
            let m = self.used[b / 64] >> (b % 64);
            if m == 0 {
                b = (b / 64 + 1) * 64;
                continue;
            }
            b += m.trailing_zeros() as usize;
            let mut i = self.bins[b];
            for _ in 0..8 {
                if i == NO {
                    break;
                }
                if self.fits(i, count, al, types) {
                    return Some(i);
                }
                i = self.pieces[i as usize].down;
            }
            b += 1;
        }
        None
    }

    unsafe fn block(
        &mut self,
        size: u64,
        alone: bool,
        types: u32,
        one: Option<Handle>,
    ) -> Option<(usize, u32)> {
        let g = gpu();
        let buffers = self.kind != Kind::Image;
        let mut block = Block {
            mem: 0,
            buffer: 0,
            addr: 0,
            map: 0,
            size,
            alone,
            empty_since: 0.0,
        };
        if buffers {
            let i = vk::BufferCreateInfo {
                size,
                usage: BUFFER_USE,
                ..Default::default()
            };
            if vk::CreateBuffer(g.dev, &i, 0, &mut block.buffer) != 0 {
                return None;
            }
        }
        let mut result = -1;
        let mut of = 0;
        let dedicated = vk::MemoryDedicatedAllocateInfo {
            image: one.unwrap_or(0),
            ..Default::default()
        };
        let flags = vk::MemoryAllocateFlagsInfo {
            flags: 2,
            next: if one.is_some() {
                &raw const dedicated as usize
            } else {
                0
            },
            ..Default::default()
        };
        for &t in self.types.iter().filter(|t| types >> **t & 1 != 0) {
            let i = vk::MemoryAllocateInfo {
                size,
                kind: t,
                next: if buffers {
                    &raw const flags as usize
                } else {
                    flags.next
                },
                ..Default::default()
            };
            result = vk::AllocateMemory(g.dev, &i, 0, &mut block.mem);
            if result == 0 {
                of = t;
                if g.memory.types[t as usize].flags & 2 != 0 {
                    vk::MapMemory(g.dev, block.mem, 0, !0, 0, &mut block.map);
                }
                break;
            }
        }
        if result != 0 {
            if block.buffer != 0 {
                vk::DestroyBuffer(g.dev, block.buffer, 0);
            }
            return None;
        }
        if buffers {
            vk::BindBufferMemory(g.dev, block.buffer, block.mem, 0);
            block.addr = vk::GetBufferDeviceAddress(
                g.dev,
                &vk::BufferDeviceAddressInfo {
                    buffer: block.buffer,
                    ..Default::default()
                },
            );
        }
        self.total += size;
        let b = Some(Box::new(block));
        Some((
            match self.blocks.iter().position(|b| b.is_none()) {
                Some(i) => {
                    self.blocks[i] = b;
                    i
                }
                None => {
                    self.blocks.push(b);
                    self.blocks.len() - 1
                }
            },
            of,
        ))
    }

    unsafe fn alloc(
        &mut self,
        size: u64,
        align: u64,
        types: u32,
        one: Option<Handle>,
    ) -> Option<Alloc> {
        let n = size.max(1).div_ceil(UNIT) as u32;
        let al = align.div_ceil(UNIT).max(1) as u32;
        let max: u64 = 64 << 20;
        let i = match if one.is_some() {
            None
        } else {
            self.find(n, al, types)
        } {
            Some(i) => {
                self.unlink(i);
                i
            }
            None => {
                let need = n as u64 * UNIT;
                let large = self.kind == Kind::Large;
                let alone = one.is_some() || !large && need > max / 4;
                let first = if self.kind == Kind::Host {
                    4 << 20
                } else {
                    16 << 20
                };
                let mut s = if one.is_some() {
                    size
                } else if alone || large {
                    need.next_multiple_of(1 << 16)
                } else {
                    (self.total / 2)
                        .next_multiple_of(1 << 20)
                        .clamp(first, max)
                        .max(need)
                };
                let on_the_card = (0..gpu().memory.type_count)
                    .filter(|t| gpu().memory.types[*t as usize].flags & 1 != 0)
                    .fold(0, |all, t| all | 1 << t);
                let picture_to_look_at = self.kind == Kind::Image && one.is_none();
                let tries = if picture_to_look_at && only_targets_fit(s) {
                    once!("the graphics card is nearly full, so new textures go into main memory");
                    [(s, !on_the_card), (s, 0), (s, !0)]
                } else {
                    let least = s.min(need.next_multiple_of(1 << 16));
                    [(s, on_the_card), (least, on_the_card), (s, !0)]
                };
                let found = tries.into_iter().find_map(|(size, among)| {
                    let possible = self.types.iter().any(|t| (types & among) >> *t & 1 != 0);
                    s = size;
                    possible.then(|| self.block(size, alone, types & among, one))?
                });
                if found.is_none() {
                    eprintln!("yx: no graphics memory left for {} MB", s >> 20);
                }
                let (b, of) = found?;
                self.piece(Piece {
                    block: b,
                    memory_type: of,
                    off: 0,
                    count: s.div_ceil(UNIT) as u32,
                    prev: NO,
                    next: NO,
                    up: NO,
                    down: NO,
                    free: false,
                })
            }
        };

        let piece = self.pieces[i as usize];
        let pad = piece.off.next_multiple_of(al) - piece.off;
        if pad > 0 {
            let j = self.piece(Piece {
                count: pad,
                next: i,
                free: false,
                ..piece
            });
            if piece.prev != NO {
                self.pieces[piece.prev as usize].next = j;
            }
            let q = &mut self.pieces[i as usize];
            q.off += pad;
            q.count -= pad;
            q.prev = j;
            self.link(j);
        }
        let p = self.pieces[i as usize];
        if p.count > n {
            let j = self.piece(Piece {
                off: p.off + n,
                count: p.count - n,
                prev: i,
                free: false,
                ..p
            });
            if p.next != NO {
                self.pieces[p.next as usize].prev = j;
            }
            let q = &mut self.pieces[i as usize];
            q.count = n;
            q.next = j;
            self.link(j);
        }
        let p = self.pieces[i as usize];
        USED.fetch_add(p.count as u64 * UNIT, Relaxed);
        Some(Alloc {
            block: &**self.blocks[p.block].as_ref().unwrap(),
            off: p.off as u64 * UNIT,
            size,
            kind: self.kind,
            piece: i,
        })
    }

    unsafe fn free(&mut self, mut i: u32) {
        let mut piece = self.pieces[i as usize];
        USED.fetch_sub(piece.count as u64 * UNIT, Relaxed);
        if piece.next != NO && self.pieces[piece.next as usize].free {
            let j = piece.next;
            self.unlink(j);
            let q = self.pieces[j as usize];
            piece.count += q.count;
            piece.next = q.next;
            if q.next != NO {
                self.pieces[q.next as usize].prev = i;
            }
            self.spare.push(j);
        }
        if piece.prev != NO && self.pieces[piece.prev as usize].free {
            let j = piece.prev;
            self.unlink(j);
            let q = self.pieces[j as usize];
            piece.count += q.count;
            piece.off = q.off;
            piece.prev = q.prev;
            if piece.next != NO {
                self.pieces[piece.next as usize].prev = j;
            }
            self.spare.push(i);
            i = j;
        }
        self.pieces[i as usize] = piece;
        if piece.prev != NO || piece.next != NO {
            self.link(i);
            return;
        }

        if matches!(self.kind, Kind::Host | Kind::Large) {
            self.blocks[piece.block].as_mut().unwrap().empty_since = now();
            self.link(i);
            return;
        }

        let another = || {
            self.pieces.iter().enumerate().any(|(k, q)| {
                q.free && q.prev == NO && q.next == NO && k as u32 != i && q.block != piece.block
            })
        };
        let kept = !self.blocks[piece.block].as_ref().unwrap().alone && !another();
        if kept {
            self.blocks[piece.block].as_mut().unwrap().empty_since = now();
            self.link(i);
            return;
        }
        self.take(i, piece.block).destroy();
    }

    fn take(&mut self, i: u32, block: usize) -> Block {
        self.spare.push(i);
        let block = self.blocks[block].take().unwrap();
        self.total -= block.size;
        *block
    }

    fn take_unused(&mut self, now: f64, kept: f64) -> Vec<Block> {
        let unused: Vec<u32> = (0..self.pieces.len() as u32)
            .filter(|i| {
                let piece = &self.pieces[*i as usize];
                piece.free
                    && piece.prev == NO
                    && piece.next == NO
                    && self.blocks[piece.block]
                        .as_ref()
                        .is_some_and(|block| now - block.empty_since >= kept)
            })
            .collect();
        unused
            .into_iter()
            .map(|i| {
                self.unlink(i);
                self.take(i, self.pieces[i as usize].block)
            })
            .collect()
    }
}

pub unsafe fn give_back_unused(now: f64) {
    let tight = under_pressure();
    let kinds: &[Kind] = if tight {
        &[
            Kind::Device,
            Kind::Bar,
            Kind::Host,
            Kind::Image,
            Kind::Window,
            Kind::Large,
        ]
    } else {
        &[Kind::Host, Kind::Large]
    };
    let kept = if tight { 0.0 } else { KEPT_EMPTY };
    for &kind in kinds {
        let unused = gpu().pools[kind as usize].lock().unwrap().take_unused(now, kept);
        for block in unused {
            block.destroy();
        }
    }
}

const BUFFER_USE: u32 = 0x201ff;

pub unsafe fn buffer(kind: Kind, size: u64, align: u64) -> Option<Alloc> {
    let kind = if kind == Kind::Host && size >= LARGE {
        Kind::Large
    } else {
        kind
    };
    gpu().pools[kind as usize]
        .lock()
        .unwrap()
        .alloc(size, align, !0, None)
}

pub unsafe fn image(i: Handle, alone: bool) -> Option<Alloc> {
    let mut memory_requirements = vk::MemoryRequirements::default();
    vk::GetImageMemoryRequirements(gpu().dev, i, &mut memory_requirements);
    let alloc = gpu().pools[Kind::Image as usize].lock().unwrap().alloc(
        memory_requirements.size,
        memory_requirements.align,
        memory_requirements.types,
        (alone && memory_requirements.size >= 1 << 20).then_some(i),
    )?;
    if vk::BindImageMemory(gpu().dev, i, alloc.block_of().mem, alloc.off) != 0 {
        free(alloc);
        return None;
    }
    Some(alloc)
}

pub unsafe fn free(alloc: Alloc) {
    if !alloc.block.is_null() {
        gpu().pools[alloc.kind as usize]
            .lock()
            .unwrap()
            .free(alloc.piece);
    }
}

#[cfg(test)]
#[test]
fn pieces() {
    let mut p = Pool::new(Kind::Host, vec![]);
    p.blocks.push(Some(Box::new(Block {
        mem: 0,
        buffer: 0,
        addr: 0,
        map: 0,
        size: 1 << 24,
        alone: false,
        empty_since: 0.0,
    })));
    let i = p.piece(Piece {
        block: 0,
        memory_type: 0,
        off: 0,
        count: 1 << 16,
        prev: NO,
        next: NO,
        up: NO,
        down: NO,
        free: false,
    });
    p.link(i);
    let mut seed = 7u64;

    fn next(s: &mut u64, n: u64) -> u64 {
        *s = s
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (*s >> 33) % n
    }
    let mut rnd = |n: u64| next(&mut seed, n);
    let mut live: Vec<Alloc> = vec![];
    for _ in 0..200000 {
        if live.is_empty() || rnd(100) < 55 {
            let k = rnd(11);
            let (s, al) = (rnd(1 << (6 + k)) + 1, 1 << rnd(17));
            if p.find(
                s.div_ceil(256) as u32,
                (al as u64).div_ceil(256).max(1) as u32,
                !0,
            )
            .is_none()
            {
                continue;
            }
            let a = unsafe { p.alloc(s, al, !0, None) }.unwrap();
            assert!(a.off % al == 0 && a.off + s <= 1 << 24);
            live.push(a);
        } else {
            let a = live.swap_remove(rnd(live.len() as u64) as usize);
            unsafe { p.free(a.piece) };
        }
        if rnd(500) == 0 {
            live.sort_by_key(|a| a.off);
            for w in live.windows(2) {
                assert!(w[0].off + w[0].size <= w[1].off);
            }
        }
    }
    for a in live {
        unsafe { p.free(a.piece) };
    }
    let f: Vec<_> = p
        .pieces
        .iter()
        .enumerate()
        .filter(|(i, q)| q.free && !p.spare.contains(&(*i as u32)))
        .map(|x| x.1.count)
        .collect();
    assert_eq!(f, [1 << 16]);

    p.total = 1 << 24;
    let emptied = p.blocks[0].as_ref().unwrap().empty_since;
    assert!(p.take_unused(emptied + KEPT_EMPTY / 2.0, KEPT_EMPTY).is_empty());
    assert_eq!(p.take_unused(emptied + KEPT_EMPTY * 2.0, KEPT_EMPTY).len(), 1);
    assert!(p.blocks[0].is_none() && p.total == 0 && p.find(1, 1, !0).is_none());
}
