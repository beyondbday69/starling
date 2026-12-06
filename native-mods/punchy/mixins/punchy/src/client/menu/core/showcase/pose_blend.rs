//! Port of `punchy.client.menu.core.showcase.PoseBlend`: blending
//! two showcase poses (per-bone matrix lerp).

use super::mat4::Mat4;
use std::collections::BTreeMap;

/// Blend two bone→matrix poses by `t`.
pub fn blend(
    a: &BTreeMap<String, Mat4>,
    b: &BTreeMap<String, Mat4>,
    t: f32,
) -> BTreeMap<String, Mat4> {
    let mut out = BTreeMap::new();
    for (bone, ma) in a {
        match b.get(bone) {
            Some(mb) => {
                let mut m = [0.0f32; 16];
                for i in 0..16 {
                    m[i] = ma[i] + (mb[i] - ma[i]) * t;
                }
                out.insert(bone.clone(), m);
            }
            None => {
                out.insert(bone.clone(), *ma);
            }
        }
    }
    for (bone, mb) in b {
        out.entry(bone.clone()).or_insert(*mb);
    }
    out
}
