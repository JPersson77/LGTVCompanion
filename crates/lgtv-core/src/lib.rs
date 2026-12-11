//! lgtv-core: shared logic for LGTV Companion (protocol, config, Wake-on-LAN).
//! No OS-specific code lives here.

pub mod button;
pub mod command;
pub mod config;
pub mod discovery;
pub mod help;
pub mod lg_api;
pub mod pairing;
pub mod paths;
pub mod power;
pub mod session;
pub mod setup;
pub mod ssap;
pub mod tls;
pub mod tools;
pub mod wol;

pub use wol::{magic_packet, parse_mac};

/// Version shown by `-help` and the usage text.
// PORT-NOTE: C++ shows APP_VERSION from Common/common_app_define.h (5.x); the Rust
// port uses its own crate version.
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
