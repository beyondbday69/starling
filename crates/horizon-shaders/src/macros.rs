//! Object-like macros: the ones packs test in `#if` lines and use inside property values
//! (spec 1.5, 1.5.1). The GLSL preprocessor's function-like macros are not needed here.

use std::collections::BTreeMap;

/// The feature flags of `iris.features.*` (spec 3.2) Horizon has. A pack that requires one of
/// them loads; one it lacks is noted. Horizon defines no `IRIS_FEATURE_<name>` macro for them
/// (spec OQ-2, docs/cleanroom/README.md): that macro family names another loader, so packs take
/// the path they take without it. `BLOCK_EMISSION_ATTRIBUTE`: terrain's
/// `at_midBlock.w` is the light its block gives. `SEPARATE_HARDWARE_SAMPLERS` (ShaderDoc,
/// "Separate Hardware Shadow Samplers"): `shadowtex0`/`shadowtex1` stay plain depth samplers when
/// hardware filtering is on, `shadowtex0HW`/`shadowtex1HW` compare; Horizon picks a comparison
/// sampler by the declared type (`sampler2DShadow`), so they always are. `HIGHER_SHADOWCOLOR`:
/// `shadowcolor2` to `shadowcolor7` beside the first two. `FADE_VARIABLE`: terrain vertex
/// programs can read the section's visibility transition as `mc_chunkFade`.
const FEATURES: [&str; 10] = [
    "BLOCK_EMISSION_ATTRIBUTE",
    "COMPUTE_SHADERS",
    "CUSTOM_IMAGES",
    "ENTITY_TRANSLUCENT",
    "FADE_VARIABLE",
    "HIGHER_SHADOWCOLOR",
    "PER_BUFFER_BLENDING",
    "REVERSED_CULLING",
    "SEPARATE_HARDWARE_SAMPLERS",
    "SSBO",
];

/// Packed Iris version reported to packs (1.11.2 -> 11102).
pub const IRIS_VERSION: u32 = 11102;

/// Vulkan/SPIR-V compiler preamble macros defined when preprocessing a shader stage.
const COMPILER_PREAMBLE: &[&str] = &[
    "GL_AMD_gpu_shader_half_float",
    "GL_AMD_shader_ballot",
    "GL_AMD_shader_trinary_minmax",
    "GL_ARB_compute_shader",
    "GL_ARB_conservative_depth",
    "GL_ARB_derivative_control",
    "GL_ARB_enhanced_layouts",
    "GL_ARB_explicit_attrib_location",
    "GL_ARB_explicit_uniform_location",
    "GL_ARB_fragment_coord_conventions",
    "GL_ARB_gpu_shader5",
    "GL_ARB_sample_shading",
    "GL_ARB_separate_shader_objects",
    "GL_ARB_shader_bit_encoding",
    "GL_ARB_shader_draw_parameters",
    "GL_ARB_shader_group_vote",
    "GL_ARB_shader_image_load_store",
    "GL_ARB_shader_image_size",
    "GL_ARB_shader_storage_buffer_object",
    "GL_ARB_shader_texture_lod",
    "GL_ARB_shading_language_420pack",
    "GL_ARB_shading_language_packing",
    "GL_ARB_texture_cube_map_array",
    "GL_ARB_texture_gather",
    "GL_ARB_texture_multisample",
    "GL_ARB_texture_query_lod",
    "GL_ARB_uniform_buffer_object",
    "GL_EXT_control_flow_attributes",
    "GL_EXT_demote_to_helper_invocation",
    "GL_EXT_nonuniform_qualifier",
    "GL_EXT_samplerless_texture_functions",
    "GL_EXT_scalar_block_layout",
    "GL_EXT_shader_image_load_formatted",
    "GL_EXT_shader_integer_mix",
    "GL_EXT_subgroup_uniform_control_flow",
    "GL_EXT_terminate_invocation",
    "GL_EXT_texture_array",
    "GL_FRAGMENT_PRECISION_HIGH",
    "GL_KHR_shader_subgroup_arithmetic",
    "GL_KHR_shader_subgroup_ballot",
    "GL_KHR_shader_subgroup_basic",
    "GL_KHR_shader_subgroup_clustered",
    "GL_KHR_shader_subgroup_quad",
    "GL_KHR_shader_subgroup_shuffle",
    "GL_KHR_shader_subgroup_shuffle_relative",
    "GL_KHR_shader_subgroup_vote",
    "GL_core_profile",
];

/// Whether `name` is one of [`FEATURES`], in any case.
fn is_feature(name: &str) -> bool {
    FEATURES.iter().any(|f| f.eq_ignore_ascii_case(name))
}

/// `MC_VERSION` of the version Horizon plays: 26.3 → 260300.
pub const MC_VERSION: u32 = mc_version(horizon_core::version::VERSION_ID);

/// The documented rule, `major * 10000 + minor * 100 + patch` (spec 1.5.1, OQ-1): `1.21` → 12100,
/// `1.7.10` → 10710. Parts that are not digits count as 0.
pub const fn mc_version(id: &str) -> u32 {
    let bytes = id.as_bytes();
    let (mut parts, mut part, mut i) = ([0u32; 3], 0, 0);
    while i < bytes.len() && part < 3 {
        match bytes[i] {
            b'.' => part += 1,
            b @ b'0'..=b'9' => parts[part] = parts[part] * 10 + (b - b'0') as u32,
            _ => break,
        }
        i += 1;
    }
    parts[0] * 10000 + parts[1] * 100 + parts[2]
}

#[derive(Clone, Debug, PartialEq)]
struct Macro {
    /// `None` for an object-like macro; the parameter names of a function-like one.
    params: Option<Vec<String>>,
    body: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Macros(BTreeMap<String, Macro>);

/// `MC_RENDER_STAGE_*` in the order the stages draw (spec 5.4); each is its index (OQ-7).
pub const RENDER_STAGES: [&str; 24] = [
    "NONE",
    "SKY",
    "SUNSET",
    "CUSTOM_SKY",
    "SUN",
    "MOON",
    "STARS",
    "VOID",
    "TERRAIN_SOLID",
    "TERRAIN_CUTOUT_MIPPED",
    "TERRAIN_CUTOUT",
    "ENTITIES",
    "BLOCK_ENTITIES",
    "DESTROY",
    "OUTLINE",
    "DEBUG",
    "HAND_SOLID",
    "TERRAIN_TRANSLUCENT",
    "TRIPWIRE",
    "PARTICLES",
    "CLOUDS",
    "RAIN_SNOW",
    "WORLD_BORDER",
    "HAND_TRANSLUCENT",
];

/// `DH_BLOCK_*`, each its index: Distant Horizons' block materials.
pub const DH_BLOCK_MATERIALS: [&str; 16] = [
    "UNKNOWN",
    "LEAVES",
    "STONE",
    "WOOD",
    "METAL",
    "DIRT",
    "LAVA",
    "DEEPSLATE",
    "SNOW",
    "SAND",
    "TERRACOTTA",
    "NETHER_STONE",
    "WATER",
    "GRASS",
    "AIR",
    "ILLUMINATED",
];

/// The value of `MC_RENDER_STAGE_<name>` (OQ-7: its index in `RENDER_STAGES`).
pub fn render_stage(name: &str) -> u32 {
    RENDER_STAGES
        .iter()
        .position(|s| *s == name)
        .unwrap_or_else(|| panic!("no render stage {name}")) as u32
}

impl Macros {
    /// The standard macros that need no renderer (spec 1.5.1): `MC_VERSION`, this system's
    /// `MC_OS_*`, the GL and GLSL versions Iris reports, the render stages and the host
    /// settings at their defaults. The GPU vendor and family arrive with the renderer
    /// (`define_renderer`).
    pub fn standard() -> Self {
        let mut m = Self::default();
        m.define("MC_VERSION", MC_VERSION.to_string());
        // Omit `MC_OS_MAC` on macOS: packs test it to switch off Apple OpenGL limits
        // (colored lighting, image stores, per-buffer blending) that MoltenVK/Metal supports.
        let os = match std::env::consts::OS {
            "windows" => Some("MC_OS_WINDOWS"),
            "linux" | "android" => Some("MC_OS_LINUX"),
            "macos" => None,
            _ => Some("MC_OS_OTHER"),
        };
        if let Some(os) = os {
            m.define(os, "");
        }
        m.define("MC_GL_VERSION", "460");
        m.define("MC_GLSL_VERSION", "460");
        for (i, stage) in RENDER_STAGES.iter().enumerate() {
            m.define(format!("MC_RENDER_STAGE_{stage}"), i.to_string());
        }
        m.define("MC_RENDER_QUALITY", "1.0");
        m.define("MC_SHADOW_QUALITY", "1.0");
        m.define("MC_HAND_DEPTH", "0.125");
        m.define("MAX_COLOR_BUFFERS", "32");
        m.define("MC_NORMAL_MAP", "");
        m.define("MC_SPECULAR_MAP", "");
        m.define("IS_IRIS", "");
        m.define("IRIS_VERSION", IRIS_VERSION.to_string());
        for feature in FEATURES {
            m.define(format!("IRIS_FEATURE_{feature}"), "");
        }
        // Distant Horizons' block materials, which Iris defines with or without the mod (packs
        // compare ids with them unguarded: Exposa's `blockID == DH_BLOCK_LEAVES`), numbered as
        // the mod's `EDhApiBlockMaterial` numbers them.
        for (i, material) in DH_BLOCK_MATERIALS.iter().enumerate() {
            m.define(format!("DH_BLOCK_{material}"), i.to_string());
        }
        // The biome categories and precipitations the `biome_category` and
        // `biome_precipitation` uniforms compare with, as custom uniforms see them (Iris's
        // replacements define them for the stage files too: Sildur's Enhanced Default reads
        // `biome_category == CAT_THE_END`). `BIOME_*` needs the world's registry.
        for (i, category) in crate::biomes::CATEGORIES.iter().enumerate() {
            m.define(format!("CAT_{category}"), i.to_string());
        }
        for (i, precipitation) in ["NONE", "RAIN", "SNOW"].iter().enumerate() {
            m.define(format!("PPT_{precipitation}"), i.to_string());
        }
        m
    }

    /// Renderer macros using generic vendor/renderer strings and `mipmap_levels`.
    pub fn define_renderer(&mut self, mipmap_levels: u32) {
        self.define("MC_GL_VENDOR_OTHER", "");
        self.define("MC_GL_RENDERER_OTHER", "");
        self.define("MC_MIPMAP_LEVEL", mipmap_levels.to_string());
    }

    /// Renderer macros classified from the Vulkan adapter's vendor and device name.
    pub fn define_adapter(
        &mut self,
        vendor_name: &str,
        renderer_name: &str,
        mipmap_levels: u32,
        per_buffer_blending: bool,
    ) {
        for v in [
            "MC_GL_VENDOR_ATI",
            "MC_GL_VENDOR_INTEL",
            "MC_GL_VENDOR_NVIDIA",
            "MC_GL_VENDOR_AMD",
            "MC_GL_VENDOR_XORG",
            "MC_GL_VENDOR_OTHER",
        ] {
            self.undef(v);
        }
        for r in [
            "MC_GL_RENDERER_RADEON",
            "MC_GL_RENDERER_GALLIUM",
            "MC_GL_RENDERER_INTEL",
            "MC_GL_RENDERER_GEFORCE",
            "MC_GL_RENDERER_QUADRO",
            "MC_GL_RENDERER_MESA",
            "MC_GL_RENDERER_APPLE",
            "MC_GL_RENDERER_OTHER",
        ] {
            self.undef(r);
        }
        let vendor = vendor_name.to_ascii_lowercase();
        let vendor_sym = if vendor.starts_with("ati") {
            "MC_GL_VENDOR_ATI"
        } else if vendor.starts_with("intel") {
            "MC_GL_VENDOR_INTEL"
        } else if vendor.starts_with("nvidia") {
            "MC_GL_VENDOR_NVIDIA"
        } else if vendor.starts_with("amd") || vendor.starts_with("radv") {
            "MC_GL_VENDOR_AMD"
        } else if vendor.starts_with("x.org") {
            "MC_GL_VENDOR_XORG"
        } else {
            "MC_GL_VENDOR_OTHER"
        };
        let renderer = renderer_name.to_ascii_lowercase();
        let renderer_sym = if renderer.starts_with("amd")
            || renderer.starts_with("ati")
            || renderer.starts_with("radeon")
        {
            "MC_GL_RENDERER_RADEON"
        } else if renderer.starts_with("gallium") {
            "MC_GL_RENDERER_GALLIUM"
        } else if renderer.starts_with("intel") {
            "MC_GL_RENDERER_INTEL"
        } else if renderer.starts_with("geforce") || renderer.starts_with("nvidia") {
            "MC_GL_RENDERER_GEFORCE"
        } else if renderer.starts_with("quadro") || renderer.starts_with("nvs") {
            "MC_GL_RENDERER_QUADRO"
        } else if renderer.starts_with("mesa") {
            "MC_GL_RENDERER_MESA"
        } else if renderer.starts_with("apple") {
            "MC_GL_RENDERER_APPLE"
        } else {
            "MC_GL_RENDERER_OTHER"
        };
        self.define(vendor_sym, "");
        self.define(renderer_sym, "");
        self.define("MC_MIPMAP_LEVEL", mipmap_levels.to_string());
        if !per_buffer_blending {
            self.undef("IRIS_FEATURE_PER_BUFFER_BLENDING");
        }
    }

    /// Defines `MC_TEXTURE_FORMAT_<NAME>` (and `_<VERSION>`) from `optifine/texture.properties`.
    pub fn define_texture_format(&mut self, properties_text: &str) {
        for raw in properties_text.lines() {
            let line = raw.split('#').next().unwrap_or("").trim();
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            if key.trim() != "format" {
                continue;
            }
            let val = value.trim();
            if val.is_empty() {
                continue;
            }
            let (name, version) = match val.split_once('/') {
                Some((n, v)) => (n.trim(), Some(v.trim()).filter(|v| !v.is_empty())),
                None => (val, None),
            };
            if name.is_empty() {
                continue;
            }
            let sym = format!(
                "MC_TEXTURE_FORMAT_{}",
                name.to_ascii_uppercase().replace('-', "_")
            );
            self.define(&sym, "");
            if let Some(ver) = version {
                self.define(format!("{sym}_{}", ver.replace(['.', '-'], "_")), "");
            }
        }
    }

    /// Defines compiler-level Vulkan/SPIR-V preamble macros and the stage macro (`GL_*_SHADER`)
    /// when preprocessing a shader stage file.
    pub(crate) fn define_compiler_stage(&mut self, path: &str) {
        for ext in COMPILER_PREAMBLE {
            self.define(*ext, "1");
        }
        self.define("VULKAN", "100");
        let lower = path.to_ascii_lowercase();
        let stage = if lower.ends_with(".vsh") {
            Some("GL_VERTEX_SHADER")
        } else if lower.ends_with(".fsh") {
            Some("GL_FRAGMENT_SHADER")
        } else if lower.ends_with(".gsh") {
            Some("GL_GEOMETRY_SHADER")
        } else if lower.ends_with(".csh") {
            Some("GL_COMPUTE_SHADER")
        } else {
            None
        };
        if let Some(stage) = stage {
            self.define(stage, "1");
        }
    }

    /// Defines `IRIS_FEATURE_<NAME>` matching the case a pack wrote if that feature is supported.
    pub(crate) fn sync_requested_features(&mut self, properties: &crate::Properties) {
        for key in ["iris.features.optional", "iris.features.required"] {
            if let Some(val) = properties.get(key) {
                for raw_name in val.split_whitespace() {
                    if is_feature(raw_name) {
                        self.define(format!("IRIS_FEATURE_{raw_name}"), "");
                    }
                }
            }
        }
    }

    /// A note for each feature `iris.features.required` names that Horizon lacks; a name matches
    /// in any case. Optional features need nothing: no macro is defined for them (see `FEATURES`).
    pub fn feature_notes(properties: &crate::Properties) -> Vec<String> {
        properties
            .get("iris.features.required")
            .unwrap_or_default()
            .split_whitespace()
            .filter(|f| !is_feature(f))
            .map(|f| format!("the pack requires `{f}`, which is not supported yet"))
            .collect()
    }

    pub fn define(&mut self, name: impl Into<String>, value: impl Into<String>) {
        let body = value.into();
        self.0.insert(name.into(), Macro { params: None, body });
    }

    /// The rest of a `#define` line: `NAME body`, or `NAME(a, b) body` (no space before the `(`)
    /// for a function-like macro.
    pub(crate) fn define_line(&mut self, rest: &str) -> Result<(), String> {
        let len = rest
            .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
            .unwrap_or(rest.len());
        let (name, tail) = rest.split_at(len);
        if name.is_empty() {
            return Err("`#define` without a name".into());
        }
        if let Some(params) = tail.strip_prefix('(') {
            let Some((params, body)) = params.split_once(')') else {
                return Err(format!("`#define {name}(` without `)`"));
            };
            let params = params
                .split(',')
                .map(|p| p.trim().to_owned())
                .filter(|p| !p.is_empty())
                .collect();
            self.define_function(name, params, body.trim());
        } else {
            self.define(name, tail.trim());
        }
        Ok(())
    }

    pub fn define_function(&mut self, name: &str, params: Vec<String>, body: &str) {
        let body = body.to_owned();
        self.0.insert(
            name.to_owned(),
            Macro {
                params: Some(params),
                body,
            },
        );
    }

    pub fn undef(&mut self, name: &str) {
        self.0.remove(name);
    }

    pub fn is_defined(&self, name: &str) -> bool {
        self.0.contains_key(name)
    }

    /// The value of an object-like macro.
    pub fn get(&self, name: &str) -> Option<&str> {
        self.0
            .get(name)
            .filter(|m| m.params.is_none())
            .map(|m| m.body.as_str())
    }

    /// Whether upcoming source lines continue a call, including one whose expanded name
    /// ends `text` and whose opening parenthesis is on the next nonempty line.
    pub(crate) fn unfinished_call(&self, text: &str, upcoming: &[&str]) -> bool {
        let (tokens, unfinished) = self.expand_tokens(expansion_tokens(text));
        unfinished
            || (tokens.iter().rfind(|t| !t.blank()).is_some_and(|t| {
                self.0.get_key_value(&t.text).is_some_and(|(name, m)| {
                    m.params.is_some() && !t.hidden.contains(&name.as_str())
                })
            }) && upcoming
                .iter()
                .map(|line| line.trim_start())
                .find(|line| !line.is_empty())
                .is_some_and(|line| line.starts_with('(')))
    }

    /// `text` with every macro expanded, repeatedly; a macro is not expanded again inside its own
    /// expansion, so `A` defined as `A + 1` stops. Function-like macros take their arguments
    /// (expanded first, raw beside `##`, which pastes) when a `(` follows their name.
    pub fn expand(&self, text: &str) -> String {
        self.expand_tokens(expansion_tokens(text))
            .0
            .iter()
            .map(|t| t.text.as_str())
            .collect()
    }

    fn expand_tokens<'a>(
        &'a self,
        mut tokens: Vec<ExpansionToken<'a>>,
    ) -> (Vec<ExpansionToken<'a>>, bool) {
        let mut i = 0;
        let mut unfinished = false;
        while i < tokens.len() {
            let Some((name, m)) = self.0.get_key_value(tokens[i].text.as_str()) else {
                i += 1;
                continue;
            };
            if tokens[i].hidden.contains(&name.as_str()) {
                i += 1;
                continue;
            }
            let mut hidden = tokens[i].hidden.clone();
            let (mut body, next) = match &m.params {
                None => (expansion_tokens(&m.body), i + 1),
                Some(params) => {
                    let Some((args, next)) = arguments(&tokens, i + 1) else {
                        unfinished |= tokens[i + 1..]
                            .iter()
                            .find(|t| !t.blank())
                            .is_some_and(|t| t.text == "(");
                        i += 1;
                        continue;
                    };
                    // A call can cross a replacement boundary. Only disabling shared by
                    // its name and closing parenthesis carries into the new replacement.
                    hidden.retain(|h| tokens[next - 1].hidden.contains(h));
                    (self.substitute(params, &args, &m.body), next)
                }
            };
            hidden.push(name);
            for token in &mut body {
                for h in &hidden {
                    if !token.hidden.contains(h) {
                        token.hidden.push(h);
                    }
                }
            }
            // Rescan the replacement together with the remaining source. Its final name
            // may consume a call there; source tokens keep their own disabling context.
            tokens.splice(i..next, body);
        }
        (tokens, unfinished)
    }

    /// A function-like macro's body with its parameters replaced.
    fn substitute<'a>(
        &'a self,
        params: &[String],
        args: &[Vec<ExpansionToken<'a>>],
        body: &str,
    ) -> Vec<ExpansionToken<'a>> {
        let tokens = lex(body);
        let pasted = |at: usize, step: isize| {
            let mut j = at as isize + step;
            while (0..tokens.len() as isize).contains(&j) && tokens[j as usize].trim().is_empty() {
                j += step;
            }
            (0..tokens.len() as isize).contains(&j) && tokens[j as usize] == "##"
        };
        let mut out = Vec::new();
        for (at, token) in tokens.iter().enumerate() {
            match params.iter().position(|p| p == token) {
                Some(k) => {
                    let arg = args.get(k).map_or(&[][..], |a| a.as_slice());
                    let from = arg.iter().position(|t| !t.blank()).unwrap_or(arg.len());
                    let end = arg.iter().rposition(|t| !t.blank()).map_or(from, |n| n + 1);
                    let arg = arg[from..end].to_vec();
                    if pasted(at, -1) || pasted(at, 1) {
                        if arg.is_empty() {
                            // An empty paste operand must not capture the preceding token.
                            out.push(ExpansionToken::new(""));
                        } else {
                            out.extend(arg);
                        }
                    } else {
                        out.extend(self.expand_tokens(arg).0);
                    }
                }
                None => out.push(ExpansionToken::new(token)),
            }
        }
        // `a ## b` → `ab`.
        let mut joined: Vec<ExpansionToken<'a>> = Vec::new();
        let mut paste = false;
        for token in out {
            if token.text == "##" {
                while joined.last().is_some_and(|t| t.blank()) {
                    joined.pop();
                }
                paste = true;
            } else if paste && token.blank() {
                continue;
            } else if paste {
                if let Some(mut left) = joined.pop() {
                    // An empty operand leaves the other token, including its hiding, intact.
                    if left.text.is_empty() {
                        left = token;
                    } else if !token.text.is_empty() {
                        left.text.push_str(&token.text);
                        left.hidden.retain(|h| token.hidden.contains(h));
                    }
                    joined.push(left);
                } else {
                    joined.push(token);
                }
                paste = false;
            } else {
                joined.push(token);
            }
        }
        joined.retain(|t| !t.text.is_empty());
        // A paste that makes no single token (`b ## (`, Alpha Piscium's
        // `colors2_colorspaces_ ## a ## _to_ ## b ##(x)`) stays the tokens it is made of, as
        // GL drivers' preprocessors leave it: the name before the `(` is then rescanned and can
        // call a macro.
        joined
            .into_iter()
            .flat_map(|token| {
                let parts = lex(&token.text);
                if parts.len() < 2 {
                    return vec![token];
                }
                parts
                    .into_iter()
                    .map(|text| ExpansionToken {
                        text: text.into(),
                        hidden: token.hidden.clone(),
                    })
                    .collect()
            })
            .collect()
    }
}

/// Disabling belongs to each token: rescanning a boundary must neither revive a recursive
/// replacement token nor hide an independent invocation in the surrounding source.
#[derive(Clone)]
struct ExpansionToken<'a> {
    text: String,
    hidden: Vec<&'a str>,
}

impl ExpansionToken<'_> {
    fn new(text: &str) -> Self {
        Self {
            text: text.into(),
            hidden: Vec::new(),
        }
    }

    fn blank(&self) -> bool {
        !self.text.is_empty() && self.text.trim().is_empty()
    }
}

fn expansion_tokens(text: &str) -> Vec<ExpansionToken<'_>> {
    lex(text).into_iter().map(ExpansionToken::new).collect()
}

/// The arguments of a call whose `(` is the next non-blank token from `i`, split at top-level
/// commas, and the index after its `)`. `None` when no `(` follows or it never closes.
fn arguments<'a>(
    tokens: &[ExpansionToken<'a>],
    mut i: usize,
) -> Option<(Vec<Vec<ExpansionToken<'a>>>, usize)> {
    while tokens.get(i)?.blank() {
        i += 1;
    }
    if tokens[i].text != "(" {
        return None;
    }
    let (mut depth, mut args, mut from) = (0, Vec::new(), i + 1);
    for (j, t) in tokens.iter().enumerate().skip(i + 1) {
        match t.text.as_str() {
            "(" => depth += 1,
            ")" if depth == 0 => {
                args.push(tokens[from..j].to_vec());
                return Some((args, j + 1));
            }
            ")" => depth -= 1,
            "," if depth == 0 => {
                args.push(tokens[from..j].to_vec());
                from = j + 1;
            }
            _ => {}
        }
    }
    None
}

/// Preprocessing tokens: identifiers, numbers (with their suffixes and exponents), runs of
/// white space, `##`, and single characters. Concatenated they give back `text`.
pub(crate) fn lex(text: &str) -> Vec<&str> {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        let c = bytes[i] as char;
        let start = i;
        i += 1;
        if is_ident_start(c) {
            while i < bytes.len() && is_ident(bytes[i] as char) {
                i += 1;
            }
        } else if c.is_ascii_digit() || (c == '.' && bytes.get(i).is_some_and(u8::is_ascii_digit)) {
            while i < bytes.len() {
                let d = bytes[i] as char;
                let exp_sign = (d == '+' || d == '-') && matches!(bytes[i - 1], b'e' | b'E');
                if !(is_ident(d) || d == '.' || exp_sign) {
                    break;
                }
                i += 1;
            }
        } else if c.is_whitespace() {
            while i < bytes.len() && (bytes[i] as char).is_whitespace() {
                i += 1;
            }
        } else if c == '#' && bytes.get(i) == Some(&b'#') {
            i += 1;
        } else {
            while !text.is_char_boundary(i) {
                i += 1;
            }
        }
        out.push(&text[start..i]);
    }
    out
}

pub(crate) fn is_ident_start(c: char) -> bool {
    c.is_ascii_alphabetic() || c == '_'
}

pub(crate) fn is_ident(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whether `fsh` translates with `m`: a program that declares what it reads only under
    /// a macro's condition translates when the condition holds.
    fn translates(fsh: &str, m: &Macros) -> Result<(), String> {
        let vsh = "#version 330\nvoid main() { gl_Position = vec4(0.0); }\n";
        let pack = crate::Pack::from_zip_bytes(
            "P.zip",
            crate::pack::tests::zip(&[
                ("shaders/composite.vsh", vsh),
                ("shaders/composite.fsh", fsh),
            ]),
        )
        .unwrap();
        crate::translate_composite(
            &crate::preprocess(&pack, "composite.vsh", m),
            &crate::preprocess(&pack, "composite.fsh", m),
            crate::Target::Buffers,
        )
        .map(|_| ())
        .map_err(|e| format!("{e:?}"))
    }

    #[test]
    fn programs_see_gl_46_and_iris_identity() {
        let fsh = "#version 460\nout vec4 c;\n\
                   #if MC_GL_VERSION == 460 && MC_GLSL_VERSION == 460 && defined IS_IRIS \\\n\
                   && IRIS_VERSION == 11102 && MAX_COLOR_BUFFERS == 32\n\
                   const float v = 1.0;\n#endif\n\
                   void main() { c = vec4(v); }\n";
        translates(fsh, &Macros::standard()).unwrap();
    }

    /// With the renderer's macros a pack sees one GL vendor and renderer, `OTHER`, and the
    /// mipmap levels terrain is drawn with.
    #[test]
    fn programs_see_the_renderers_vendor_and_mipmap_levels() {
        let fsh = "#version 330\nout vec4 c;\n\
                   #if defined MC_GL_VENDOR_OTHER && defined MC_GL_RENDERER_OTHER && MC_MIPMAP_LEVEL == 2\n\
                   const float v = 1.0;\n#endif\n\
                   #if defined MC_GL_VENDOR_NVIDIA || defined MC_GL_RENDERER_GEFORCE\nconst float v = 2.0;\n#endif\n\
                   void main() { c = vec4(v); }\n";
        let mut m = Macros::standard();
        m.define_renderer(2);
        translates(fsh, &m).unwrap();
    }

    /// Packs take their normal- and specular-map branches, as they do with the maps on: a
    /// declaration made only there is seen.
    #[test]
    fn programs_take_the_normal_and_specular_map_branches() {
        let fsh = "#version 330\nout vec4 c;\n\
                   #ifdef MC_NORMAL_MAP\nconst float bump = 1.0;\n#endif\n\
                   #ifdef MC_SPECULAR_MAP\nconst float shine = 2.0;\n#endif\n\
                   void main() { c = vec4(bump, shine, 0.0, 1.0); }\n";
        translates(fsh, &Macros::standard()).unwrap();
    }

    /// Supported required features load without notes and define their `IRIS_FEATURE_*` macro;
    /// unsupported required features still produce a note.
    #[test]
    fn required_features_are_noted_and_supported_defined() {
        let properties = crate::Properties::parse(
            "iris.features.optional = COMPUTE_SHADERS ssbo NOT_A_FEATURE\n\
             iris.features.required = BLOCK_EMISSION_ATTRIBUTE HIGHER_SHADOWCOLOR custom_images \
             Not_A_Feature\n",
            &Macros::standard(),
        );
        assert_eq!(
            Macros::feature_notes(&properties),
            ["the pack requires `Not_A_Feature`, which is not supported yet"]
        );
        let mut m = Macros::standard();
        m.define_renderer(4);
        assert!(m.is_defined("IRIS_FEATURE_CUSTOM_IMAGES"));
        assert!(m.is_defined("IRIS_FEATURE_SSBO"));
        assert!(m.is_defined("IRIS_FEATURE_COMPUTE_SHADERS"));
    }

    #[test]
    fn versions_follow_the_documented_rule() {
        assert_eq!(mc_version("1.21"), 12100);
        assert_eq!(mc_version("1.21.0"), 12100);
        assert_eq!(mc_version("1.7.10"), 10710);
        assert_eq!(mc_version("26.3"), 260300);
        assert_eq!(MC_VERSION, 260300);
        assert_eq!(Macros::standard().get("MC_VERSION"), Some("260300"));
    }

    #[test]
    fn distant_horizons_block_materials_are_defined_without_the_mod() {
        let m = Macros::standard();
        assert_eq!(m.get("DH_BLOCK_UNKNOWN"), Some("0"));
        assert_eq!(m.get("DH_BLOCK_LEAVES"), Some("1"));
        assert_eq!(m.get("DH_BLOCK_WATER"), Some("12"));
        assert_eq!(m.get("DH_BLOCK_ILLUMINATED"), Some("15"));
        assert_eq!(m.get("DISTANT_HORIZONS"), None);
    }

    #[test]
    fn biome_categories_and_precipitations_are_macros_as_custom_uniforms_see_them() {
        let m = Macros::standard();
        let constants = crate::biomes::constants(&[]);
        for (name, value) in &constants {
            assert_eq!(m.get(name), Some(value.to_string().as_str()), "{name}");
        }
        assert_eq!(m.get("CAT_THE_END"), Some("8"));
        assert_eq!(m.get("PPT_SNOW"), Some("2"));
    }

    #[test]
    fn expansion_replaces_whole_words_and_stops_on_recursion() {
        let mut m = Macros::default();
        m.define("RES", "SIZE");
        m.define("SIZE", "512");
        m.define("LOOP", "LOOP + 1");
        assert_eq!(m.expand("RES RES 0.5"), "512 512 0.5");
        assert_eq!(
            m.expand("RESOLUTION colortex4 LOOP"),
            "RESOLUTION colortex4 LOOP + 1"
        );
        m.define("e5", "x");
        assert_eq!(m.expand("1e5"), "1e5");
    }

    #[test]
    fn function_like_macros_take_arguments_and_paste() {
        let mut m = Macros::default();
        m.define("N", "4");
        m.define_function("SQ", vec!["x".into()], "((x) * (x))");
        m.define_function("CAT", vec!["a".into(), "b".into()], "a ## b");
        m.define_function("PI", vec![], "3.14");
        assert_eq!(m.expand("SQ(N + 1)"), "((4 + 1) * (4 + 1))");
        assert_eq!(m.expand("SQ(min(N, 2))"), "((min(4, 2)) * (min(4, 2)))");
        assert_eq!(m.expand("CAT(N, 2) CAT(col, ortex4)"), "N2 colortex4");
        assert_eq!(m.expand("PI() SQ SQ(1"), "3.14 SQ SQ(1");
        assert_eq!(m.get("SQ"), None);
    }
}
