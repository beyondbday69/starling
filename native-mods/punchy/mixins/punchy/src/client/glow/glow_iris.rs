//! Port of `punchy.client.glow.GlowIris`: the glow pass under
//! Iris shader packs — with a shader pack active, Java disables
//! its own glow pass (the pack's emissive handling replaces it)
//! unless the pack declares no emissive support. The decision
//! is kept here as data so the host passes the pack state in;
//! Horizon's own shader packs are Stage 7 territory, so the
//! glue currently always reports no pack.

/// Whether Punchy's own glow pass runs.
pub fn glow_pass_active(shader_pack_active: bool, pack_supports_emissive: bool) -> bool {
    !shader_pack_active || !pack_supports_emissive
}
