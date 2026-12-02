//! Deterministic, salted draws for attached effects. This is separate from the
//! stateful emitter and trail random streams.

pub fn mix(x: i64) -> i64 {
    let mut x = x as u64;
    x ^= x >> 33;
    x = x.wrapping_mul(0xff51_afd7_ed55_8ccd);
    x ^= x >> 33;
    x = x.wrapping_mul(0xc4ce_b9fe_1a85_ec53);
    (x ^ (x >> 33)) as i64
}

pub fn seed(seed: i64, salt: i64) -> i64 {
    mix(seed
        .wrapping_mul(-7_046_029_254_386_353_131)
        .wrapping_add(salt))
}

pub fn unit(key: i64, salt: i64) -> f32 {
    ((seed(key, salt) as u64) >> 40) as f32 / 16_777_216.0
}

pub fn signed(key: i64, salt: i64) -> f32 {
    unit(key, salt) * 2.0 - 1.0
}

pub fn below(key: i64, salt: i64, bound: i32) -> i32 {
    (((seed(key, salt) as u64) >> 1) % bound as u64) as i32
}

pub fn of(text: &str) -> i64 {
    mix(text.encode_utf16().fold(1_125_899_906_842_597_i64, |h, c| {
        h.wrapping_mul(31).wrapping_add(i64::from(c))
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn salted_draws_match_fabric_including_supplementary_characters() {
        assert_eq!(of("blade/🗡"), 0x475b_55d9_a715_7202);
        assert_eq!(seed(-23, 951), 0x21e6_afdb_eeff_6182);
        assert_eq!(signed(-23, 951).to_bits(), 0xbf3c_32a2);
        assert_eq!(below(-23, 951, 31), 14);
    }
}
