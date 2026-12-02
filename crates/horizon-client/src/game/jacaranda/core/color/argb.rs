/// Packed `0xAARRGGBB`, with the same byte order in config files and CPU effects.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub struct Argb(pub u32);

impl Argb {
    pub const TRANSPARENT: Self = Self(0);
    pub const BLACK: Self = Self(0xff00_0000);
    pub const WHITE: Self = Self(0xffff_ffff);

    pub const fn a(self) -> u8 {
        (self.0 >> 24) as u8
    }

    pub const fn r(self) -> u8 {
        (self.0 >> 16) as u8
    }

    pub const fn g(self) -> u8 {
        (self.0 >> 8) as u8
    }

    pub const fn b(self) -> u8 {
        self.0 as u8
    }

    pub fn of(a: i32, r: i32, g: i32, b: i32) -> Self {
        Self(u32::from_be_bytes(
            [a, r, g, b].map(|v| v.clamp(0, 255) as u8),
        ))
    }

    pub fn of_float(a: f32, r: f32, g: f32, b: f32) -> Self {
        Self::of(
            round(a * 255.0),
            round(r * 255.0),
            round(g * 255.0),
            round(b * 255.0),
        )
    }

    pub const fn opaque(self) -> Self {
        Self(self.0 | Self::BLACK.0)
    }

    pub fn with_alpha(self, alpha: i32) -> Self {
        Self((alpha.clamp(0, 255) as u32) << 24 | (self.0 & 0x00ff_ffff))
    }

    pub fn mul_alpha(self, factor: f32) -> Self {
        self.with_alpha(round(f32::from(self.a()) * factor.clamp(0.0, 1.0)))
    }

    pub fn scale_rgb(self, factor: f32) -> Self {
        let scale = |c| round(f32::from(c) * factor);
        Self::of(
            i32::from(self.a()),
            scale(self.r()),
            scale(self.g()),
            scale(self.b()),
        )
    }

    pub fn lerp(self, other: Self, t: f32) -> Self {
        let t = t.clamp(0.0, 1.0);
        let mix = |a, b| {
            let a = f32::from(a);
            round(a + (f32::from(b) - a) * t)
        };
        Self::of(
            mix(self.a(), other.a()),
            mix(self.r(), other.r()),
            mix(self.g(), other.g()),
            mix(self.b(), other.b()),
        )
    }

    pub fn lighten(self, amount: f32) -> Self {
        self.lerp(Self::WHITE, amount)
            .with_alpha(i32::from(self.a()))
    }

    pub fn darken(self, amount: f32) -> Self {
        self.lerp(Self::BLACK, amount)
            .with_alpha(i32::from(self.a()))
    }

    pub fn rgb(self) -> [f32; 3] {
        [self.r(), self.g(), self.b()].map(|channel| f32::from(channel) / 255.0)
    }

    pub fn luminance(self) -> f32 {
        (0.2126 * f32::from(self.r()) + 0.7152 * f32::from(self.g()) + 0.0722 * f32::from(self.b()))
            / 255.0
    }

    pub fn to_hsv(self) -> [f32; 3] {
        let [r, g, b] = self.rgb();
        let max = r.max(g.max(b));
        let min = r.min(g.min(b));
        let d = max - min;
        let mut hue = if d <= 1e-6 {
            0.0
        } else if max == r {
            (g - b) / d / 6.0
        } else if max == g {
            ((b - r) / d + 2.0) / 6.0
        } else {
            ((r - g) / d + 4.0) / 6.0
        };
        if hue < 0.0 {
            hue += 1.0;
        }
        let saturation = if max <= 1e-6 { 0.0 } else { d / max };
        [hue, saturation, max]
    }

    pub fn from_hsv(h: f32, s: f32, v: f32, alpha: i32) -> Self {
        let s = s.clamp(0.0, 1.0);
        let v = v.clamp(0.0, 1.0);
        let hh = (h - h.floor()) * 6.0;
        let sector = hh.floor() as i32;
        let f = hh - sector as f32;
        let p = v * (1.0 - s);
        let q = v * (1.0 - s * f);
        let t = v * (1.0 - s * (1.0 - f));
        let [r, g, b] = match sector % 6 {
            0 => [v, t, p],
            1 => [q, v, p],
            2 => [p, v, t],
            3 => [p, q, v],
            4 => [t, p, v],
            _ => [v, p, q],
        };
        Self::of(alpha, round(r * 255.0), round(g * 255.0), round(b * 255.0))
    }

    pub fn parse(text: &str, fallback: Self) -> Self {
        let s = text.trim_matches(|c| c <= ' ');
        let s = s
            .strip_prefix('#')
            .or_else(|| s.strip_prefix("0x"))
            .or_else(|| s.strip_prefix("0X"))
            .unwrap_or(s);
        match (s.len(), s.is_ascii()) {
            (3, true) if s.bytes().all(|b| b.is_ascii_hexdigit()) => {
                // Each digit expands to a full channel (e.g. #af2 -> #aaff22).
                let digits = u32::from_str_radix(s, 16).expect("three hexadecimal digits");
                Self::of(
                    255,
                    ((digits >> 8) * 17) as i32,
                    (((digits >> 4) & 15) * 17) as i32,
                    ((digits & 15) * 17) as i32,
                )
            }
            (6, true) => u32::from_str_radix(s, 16).map_or(fallback, |v| Self(v).opaque()),
            (8, true) => i64::from_str_radix(s, 16).map_or(fallback, |v| Self(v as u32)),
            _ => fallback,
        }
    }

    pub fn hex(self) -> String {
        if self.a() == 255 {
            format!("#{:06X}", self.0 & 0x00ff_ffff)
        } else {
            format!("#{:08X}", self.0)
        }
    }
}

/// Nearest integer, ties toward positive infinity (Java's float round).
pub(in super::super) fn round(value: f32) -> i32 {
    let lo = value.floor();
    (lo + f32::from(u8::from(value - lo >= 0.5))) as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn color_input_retains_alpha_and_shorthand() {
        assert_eq!(Argb::parse("  #aF2  ", Argb::BLACK), Argb(0xffaa_ff22));
        assert_eq!(Argb::parse("0Xbeffaa", Argb::BLACK).hex(), "#BEFFAA");
        assert_eq!(Argb::parse("#80403020", Argb::BLACK).hex(), "#80403020");
        assert_eq!(Argb::parse("#💚12", Argb::BLACK), Argb::BLACK);
    }

    #[test]
    fn channel_math_preserves_alpha_where_expected() {
        let color = Argb(0x8140_8040);
        assert_eq!(color.lighten(0.5), Argb(0x81a0_c0a0));
        assert_eq!(color.darken(0.5), Argb(0x8120_4020));
        assert_eq!(color.mul_alpha(0.5), Argb(0x4140_8040));
        assert_eq!(color.scale_rgb(2.0), Argb(0x8180_ff80));
    }

    #[test]
    fn hsv_wraps_negative_hue() {
        let color = Argb::from_hsv(-1.0 / 6.0, 1.0, 1.0, 64);
        assert_eq!(color, Argb(0x40ff_00ff));
        let [h, s, v] = color.to_hsv();
        assert!((h - 5.0 / 6.0).abs() < 1e-6);
        assert_eq!([s, v], [1.0, 1.0]);
    }
}
