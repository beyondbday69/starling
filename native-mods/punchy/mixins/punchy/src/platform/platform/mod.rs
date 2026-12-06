//! Port of the Java package `punchy.platform`: the Fabric service
//! implementations, which become the Horizon implementations of the
//! `services` traits (the bundle glue supplies the host facts).
//! Java has both `Services.java` and a `services/` package; Rust
//! cannot have `services.rs` beside `services/mod.rs` under one name,
//! so the traits keep the name `services` (explicit path) and the
//! `Services` holder is `service_registry` (explicit path to
//! `services.rs`).

pub mod fabric_client_platform;
pub mod fabric_platform_helper;
#[path = "services.rs"]
pub mod service_registry;
#[path = "services/mod.rs"]
pub mod services;
