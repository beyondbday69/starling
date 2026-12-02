use super::super::format::choices;

choices! {
    #[repr(u8)]
    GlyphAlphabet, Enchanting, "glyph_alphabet";
    Enchanting => ("ENCHANTING", "enchanting"),
    Illager => ("ILLAGER", "illager"),
    Cyrillic => ("CYRILLIC", "cyrillic"),
    Greek => ("GREEK", "greek"),
    Hiragana => ("HIRAGANA", "hiragana"),
    Katakana => ("KATAKANA", "katakana"),
    Futhark => ("FUTHARK", "futhark"),
    Hangul => ("HANGUL", "hangul"),
    Nordic => ("NORDIC", "nordic"),
}

impl GlyphAlphabet {
    pub const LETTERS: usize = 26;

    const fn base(self) -> i32 {
        // The first two alphabets share a texture, the other alphabets each
        // use one text-font sheet. Keep their original reserved key ranges.
        match self {
            Self::Enchanting => 0,
            Self::Illager => 32,
            alphabet => (alphabet as i32 - 1) * 64,
        }
    }

    pub const fn letters(self) -> usize {
        if self.uses_text_font() {
            self.code_points().len()
        } else {
            Self::LETTERS
        }
    }

    pub const fn uses_text_font(self) -> bool {
        !self.code_points().is_empty()
    }

    pub const fn code_points(self) -> &'static [u32] {
        match self {
            Self::Enchanting | Self::Illager => &[],
            Self::Cyrillic => &CYRILLIC,
            Self::Greek => &GREEK,
            Self::Hiragana => &HIRAGANA,
            Self::Katakana => &KATAKANA,
            Self::Futhark => &[
                5792, 5794, 5798, 5800, 5809, 5810, 5815, 5817, 5818, 5822, 5825, 5827, 5831, 5832,
                5833, 5834, 5839, 5842, 5846, 5847, 5850, 5852, 5854, 5855,
            ],
            Self::Hangul => &HANGUL,
            Self::Nordic => &[
                5792, 5794, 5798, 5804, 5809, 5812, 5820, 5822, 5825, 5829, 5835, 5839, 5842, 5848,
                5850, 5862,
            ],
        }
    }

    pub fn key(self, letter: i32) -> i32 {
        self.base() + letter.rem_euclid(self.letters() as i32)
    }

    pub fn of_key(key: i32) -> Self {
        let index = if key < 64 {
            usize::from(key >= 32)
        } else {
            (key / 64 + 1) as usize
        };
        Self::VALUES[index.min(Self::VALUES.len() - 1)]
    }

    pub fn letter_of(key: i32) -> usize {
        let alphabet = Self::of_key(key);
        (key - alphabet.base()).rem_euclid(alphabet.letters() as i32) as usize
    }
}

const fn sequence<const N: usize>(mut next: u32, skip: u32) -> [u32; N] {
    let mut result = [0; N];
    let mut i = 0;
    while i < N {
        if next == skip {
            next += 1;
        }
        result[i] = next;
        next += 1;
        i += 1;
    }
    result
}

const CYRILLIC: [u32; 32] = sequence(1040, 0);
const GREEK: [u32; 24] = sequence(913, 930);
const HANGUL: [u32; 51] = sequence(12593, 0);

const HIRAGANA: [u32; 46] = [
    12354, 12356, 12358, 12360, 12362, 12363, 12365, 12367, 12369, 12371, 12373, 12375, 12377,
    12379, 12381, 12383, 12385, 12388, 12390, 12392, 12394, 12395, 12396, 12397, 12398, 12399,
    12402, 12405, 12408, 12411, 12414, 12415, 12416, 12417, 12418, 12420, 12422, 12424, 12425,
    12426, 12427, 12428, 12429, 12431, 12434, 12435,
];
const KATAKANA: [u32; 46] = {
    let mut table = HIRAGANA;
    let mut i = 0;
    while i < table.len() {
        table[i] += 96;
        i += 1;
    }
    table
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atlas_keys_round_trip_with_the_original_reserved_ranges() {
        for (alphabet, base) in GlyphAlphabet::VALUES
            .iter()
            .copied()
            .zip([0, 32, 64, 128, 192, 256, 320, 384, 448])
        {
            assert_eq!(alphabet.key(0), base);
            let last = alphabet.key(-1);
            assert_eq!(GlyphAlphabet::of_key(last), alphabet);
            assert_eq!(GlyphAlphabet::letter_of(last), alphabet.letters() - 1);
        }
        assert_eq!(GlyphAlphabet::Greek.code_points()[17], 'Σ' as u32);
        assert_eq!(GlyphAlphabet::Katakana.code_points()[45], 'ン' as u32);
        assert_eq!(GlyphAlphabet::letter_of(-1), 25);
    }
}
