//! Rectangular rim strips and outer corners of a filled pixel grid, in cell
//! coordinates. Only exposed edges are emitted; consecutive edges merge.

use std::{
    collections::HashMap,
    sync::{Arc, LazyLock, Mutex},
};

use super::math::round;

#[derive(Clone, Copy, Eq, Hash, PartialEq)]
struct Key {
    mask: u64,
    cols: i32,
    rows: i32,
    width: i32,
    height: i32,
    inset: i32,
}

pub type RimBox = [f32; 6];

pub fn boxes(filled: &[bool], cols: i32, rows: i32, w: f32, h: f32, inset: f32) -> Arc<[RimBox]> {
    const MAX: usize = 512;
    static CACHE: LazyLock<Mutex<HashMap<Key, Arc<[RimBox]>>>> = LazyLock::new(Mutex::default);
    let key = Key {
        mask: hash(&filled[..(cols * rows) as usize]),
        cols,
        rows,
        width: round(w * 1024.0),
        height: round(h * 1024.0),
        inset: round(inset * 4096.0),
    };
    let mut cache = CACHE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(found) = cache.get(&key) {
        return found.clone();
    }
    if cache.len() >= MAX {
        cache.clear();
    }
    let result: Arc<[RimBox]> = build(filled, cols, rows, w, h, inset).into();
    cache.insert(key, result.clone());
    result
}

pub fn build(filled: &[bool], cols: i32, rows: i32, w: f32, h: f32, inset: f32) -> Vec<RimBox> {
    let at = |x, y| x >= 0 && x < cols && y >= 0 && y < rows && filled[(y * cols + x) as usize];
    let edge = |x, y, dx, dy| at(x, y) && !at(x + dx, y + dy);
    let bounds = |at: i32, side, width| {
        if side < 0 {
            [at as f32 - width, at as f32 + inset]
        } else {
            [(at + 1) as f32 - inset, (at + 1) as f32 + width]
        }
    };
    let mut out = Vec::with_capacity(32);
    for r in 0..rows {
        for side in [-1, 1] {
            let mut c = 0;
            while c < cols {
                if edge(c, r, 0, side) {
                    let start = c;
                    while c + 1 < cols && edge(c + 1, r, 0, side) {
                        c += 1;
                    }
                    let [y0, y1] = bounds(r, side, h);
                    out.push([start as f32, y0, (c + 1) as f32, y1, 0.0, side as f32]);
                }
                c += 1;
            }
        }
    }
    for c in 0..cols {
        for side in [-1, 1] {
            let mut r = 0;
            while r < rows {
                if edge(c, r, side, 0) {
                    let start = r;
                    while r + 1 < rows && edge(c, r + 1, side, 0) {
                        r += 1;
                    }
                    let [x0, x1] = bounds(c, side, w);
                    out.push([x0, start as f32, x1, (r + 1) as f32, side as f32, 0.0]);
                }
                r += 1;
            }
        }
    }
    for r in 0..rows {
        for c in 0..cols {
            if !at(c, r) {
                continue;
            }
            for sc in [-1, 1] {
                for sr in [-1, 1] {
                    if !at(c + sc, r) && !at(c, r + sr) && !at(c + sc, r + sr) {
                        let [x0, x1] = bounds(c, sc, w);
                        let [y0, y1] = bounds(r, sr, h);
                        out.push([x0, y0, x1, y1, sc as f32, sr as f32]);
                    }
                }
            }
        }
    }
    out
}

fn hash(filled: &[bool]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325_u64;
    for bits in filled.chunks(64) {
        let word = bits
            .iter()
            .fold(0_u64, |word, &bit| (word << 1) | u64::from(bit));
        h = (h ^ word).wrapping_mul(1_099_511_628_211);
        h ^= h >> 29;
    }
    h ^ filled.len() as u64
}
