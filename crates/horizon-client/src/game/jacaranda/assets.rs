//! The built-in pack and adapters for fonts and particle sheets in the resolved client stack.

use std::{io, sync::OnceLock};

use horizon_assets::resource_source::{Resource, ResourceSource};
use horizon_client::packs::{Pack, Source};

use super::core::{
    particle::ParticleSheet,
    style::font_sheet::{self, Picture},
};

/// Keep one asset tree for the native mod and the built-in client implementation.
macro_rules! embedded_asset {
    ($name:literal) => {
        include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../native-mods/jacaranda/assets/jacaranda/",
            $name,
        ))
    };
}

macro_rules! embedded_assets {
    ($($name:literal),+ $(,)?) => {
        &[$((concat!("assets/jacaranda/", $name), embedded_asset!($name))),+]
    };
}

const ASSETS: &[(&str, &[u8])] = embedded_assets![
    "font/body.json",
    "font/title.json",
    "icon.png",
    "lang/en_us.json",
    "textures/font/body.png",
    "textures/font/title.png",
    "textures/gui/logo.png",
    "textures/gui/logo.png.mcmeta",
];

const PARTICLE_SHEETS: &[(&str, &[u8])] = &[
    (
        ParticleSheet::Painted.resource_path(),
        embedded_asset!("textures/particle/sheet.png"),
    ),
    (
        ParticleSheet::Light.resource_path(),
        embedded_asset!("textures/particle/sheet_light.png"),
    ),
];

pub(in crate::game) fn pack() -> Pack {
    static PACK: OnceLock<Pack> = OnceLock::new();
    PACK.get_or_init(|| {
        let files = ASSETS
            .iter()
            .chain(PARTICLE_SHEETS)
            .map(|&(name, bytes)| (name.to_owned(), Resource::bytes(bytes.to_vec())))
            .collect();
        Pack::mod_layer(
            "jacaranda".into(),
            Source::Opened(ResourceSource::indexed(files)),
        )
    })
    .clone()
}

/// CPU pixels for the selected blending mode, as supplied by this resource generation.
/// The light sheet is already premultiplied; don't transform it at upload.
#[allow(
    dead_code,
    reason = "uploaded by the Jacaranda render passes in Step 5"
)]
pub struct ParticleImage {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

#[allow(
    dead_code,
    reason = "uploaded by the Jacaranda render passes in Step 5"
)]
impl ParticleImage {
    pub fn load(source: &ResourceSource, sheet: ParticleSheet) -> io::Result<Self> {
        const MAX_DIMENSION: u32 = 4096;
        let path = sheet.resource_path();
        let bytes = source.read_limited(path, 32 * 1024 * 1024)?;
        if !horizon_client::hud::png_bytes_size(&bytes).is_some_and(|(w, h)| {
            (1..=MAX_DIMENSION).contains(&w) && (1..=MAX_DIMENSION).contains(&h)
        }) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("invalid or oversized particle sheet: {path}"),
            ));
        }
        let (width, height, rgba) = horizon_client::hud::decode_bytes(&bytes).map_err(|error| {
            io::Error::new(io::ErrorKind::InvalidData, format!("{path}: {error}"))
        })?;
        Ok(Self {
            width,
            height,
            rgba,
        })
    }
}

/// The pack resolver already flattens font definitions into provider priority order.
#[allow(
    dead_code,
    reason = "the glyph renderer is wired in a subsequent Jacaranda port step"
)]
pub struct FontSource<'a>(pub &'a ResourceSource);

impl font_sheet::Source for FontSource<'_> {
    fn bytes(&self, id: &str) -> io::Result<Option<Vec<u8>>> {
        let (namespace, path) = id.split_once(':').unwrap_or(("minecraft", id));
        match self.0.read(&format!("assets/{namespace}/{path}")) {
            Ok(bytes) => Ok(Some(bytes)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error),
        }
    }

    fn picture(&self, id: &str) -> io::Result<Option<Picture>> {
        let Some(bytes) = self.bytes(id)? else {
            return Ok(None);
        };
        let (width, height, rgba) = horizon_client::hud::decode_bytes(&bytes)
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error.to_string()))?;
        let argb = rgba
            .as_chunks::<4>()
            .0
            .iter()
            .map(|&[r, g, b, a]| u32::from_be_bytes([a, r, g, b]))
            .collect();
        Ok(Some(Picture {
            width: width as usize,
            height: height as usize,
            argb,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use font_sheet::FontSheet;
    use horizon_client::{lang::Language, packs};

    #[test]
    fn client_pack_supplies_jacaranda_fonts_and_sheets_below_player_packs() {
        let mut painted = Vec::new();
        {
            let mut png = png::Encoder::new(&mut painted, 4, 4);
            png.set_color(png::ColorType::Rgba);
            png.set_depth(png::BitDepth::Eight);
            png.write_header()
                .unwrap()
                .write_image_data(&[37; 64])
                .unwrap();
        }
        let override_assets = ResourceSource::indexed(
            [
                (
                    "assets/jacaranda/lang/en_us.json".into(),
                    Resource::bytes(br#"{"jacaranda.title":"Pack title"}"#.to_vec()),
                ),
                (
                    ParticleSheet::Painted.resource_path().into(),
                    Resource::bytes(painted),
                ),
            ]
            .into(),
        );
        let source = packs::resources(
            ResourceSource::default(),
            &[
                pack(),
                Pack::mod_layer("player".into(), Source::Opened(override_assets)),
            ],
        )
        .unwrap();
        let language = Language::load(&[&source], "en_us");
        assert_eq!(language.get("jacaranda.title"), Some("Pack title"));
        assert_eq!(language.get("key.jacaranda.open"), Some("Open Jacaranda"));
        assert_eq!(
            language.get("jacaranda.emit_shape.edge"),
            Some("Along the edge")
        );
        for font in ["jacaranda:body", "jacaranda:title"] {
            let sheet = FontSheet::build_font(&FontSource(&source), font, &['A' as u32])
                .unwrap()
                .unwrap();
            assert!(sheet.argb.iter().any(|pixel| pixel >> 24 != 0));
        }
        let painted = ParticleImage::load(&source, ParticleSheet::Painted).unwrap();
        assert_eq!((painted.width, painted.height), (4, 4));
        assert_eq!(painted.rgba, [37; 64]);
        let light = ParticleImage::load(&source, ParticleSheet::Light).unwrap();
        assert_eq!((light.width, light.height), (256, 256));
        let (pixels, tail) = light.rgba.as_chunks::<4>();
        assert!(tail.is_empty());
        assert!(pixels.iter().any(|p| p[3] != 0));
        assert!(pixels.iter().all(|p| *p == [p[3]; 4]));
    }
}
