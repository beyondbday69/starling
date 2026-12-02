//! The seeded SplitMix stream used by Jacaranda emitters. See Steele, Lea and
//! Flood, *Fast Splittable Pseudorandom Number Generators* (SPLITMIX), and
//! Stafford's Mix13 and Mix04 bit mixers.

pub(super) struct SplitMix(u64);

impl SplitMix {
    pub(super) fn new(seed: u64) -> Self {
        Self(seed)
    }

    fn advance(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        self.0
    }

    pub(super) fn unit(&mut self) -> f64 {
        let z = self.advance();
        let z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        let z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
    }

    fn bits32(&mut self) -> u32 {
        let z = self.advance();
        let z = (z ^ (z >> 33)).wrapping_mul(0x62a9_d9ed_7997_05f5);
        ((z ^ (z >> 28)).wrapping_mul(0xcb24_d0a5_c88c_35b3) >> 32) as u32
    }

    pub(super) fn sign(&mut self) -> f32 {
        if self.bits32() >> 31 != 0 { 1.0 } else { -1.0 }
    }

    pub(super) fn index(&mut self, len: usize) -> usize {
        debug_assert!((1..=i32::MAX as usize).contains(&len));
        let len = len as u32;
        if len.is_power_of_two() {
            return (self.bits32() & (len - 1)) as usize;
        }
        // Use whole multiples of the bound so the last partial interval cannot
        // bias one index. The signed JDK API draws from 31 non-sign bits here.
        let limit = ((1 << 31) / len) * len;
        loop {
            let candidate = self.bits32() >> 1;
            if candidate < limit {
                return (candidate % len) as usize;
            }
        }
    }

    pub(super) fn direction(&mut self) -> [f32; 3] {
        let up = self.unit() * 2.0 - 1.0;
        let azimuth = self.unit() * std::f64::consts::TAU;
        let flat = (1.0 - up * up).sqrt();
        let (sin, cos) = azimuth.sin_cos();
        [(flat * cos) as f32, up as f32, (flat * sin) as f32]
    }
}
