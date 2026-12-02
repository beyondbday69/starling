//! Reusable set for quantized silhouette positions. Clearing normally advances
//! the stamp instead of scanning the table.

pub(super) struct LongSet {
    keys: Vec<i64>,
    stamps: Vec<u32>,
    stamp: u32,
    len: usize,
}

impl Default for LongSet {
    fn default() -> Self {
        Self {
            keys: vec![0; 256],
            stamps: vec![0; 256],
            stamp: 1,
            len: 0,
        }
    }
}

impl LongSet {
    pub fn clear(&mut self) {
        self.len = 0;
        self.stamp = self.stamp.wrapping_add(1);
        if self.stamp == 0 {
            self.stamps.fill(0);
            self.stamp = 1;
        }
    }

    pub fn insert(&mut self, key: i64) -> bool {
        if (self.len + 1) * 2 > self.keys.len() {
            let n = self.keys.len() * 2;
            let keys = std::mem::replace(&mut self.keys, vec![0; n]);
            let stamps = std::mem::replace(&mut self.stamps, vec![0; n]);
            let old = self.stamp;
            self.stamp = 1;
            self.len = 0;
            for (key, stamp) in keys.into_iter().zip(stamps) {
                if stamp == old {
                    self.place(key);
                }
            }
        }
        self.place(key)
    }

    fn place(&mut self, key: i64) -> bool {
        let mask = self.keys.len() - 1;
        let mut i = ((key as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 40) as usize & mask;
        while self.stamps[i] == self.stamp {
            if self.keys[i] == key {
                return false;
            }
            i = (i + 1) & mask;
        }
        self.stamps[i] = self.stamp;
        self.keys[i] = key;
        self.len += 1;
        true
    }
}
