//! Enso Server: what this fork of herdrdev/herdr-core builds without, in one place.
//!
//! Upstream's files stay; a Cargo feature (all off by default) decides whether
//! each part can start. Search for `crate::enso::` to find every gate.

use crate::rpc::RpcError;

/// Herdr's encrypted device network (iroh, relays, Herdr Cloud login). Off: the
/// core never opens an endpoint and the login, join, invite and network commands refuse.
pub(crate) const NETWORK: bool = cfg!(feature = "network");

/// Linux: start the core and holders as systemd user services. Off: they start
/// as plain detached processes, as they do where no user manager runs.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub(crate) const SYSTEMD: bool = cfg!(feature = "systemd");

/// Download builds from upstream's release service (`update`, and installing on a
/// machine of another kind). Off: only `update --from <file>` and copying this build.
pub(crate) const RELEASES: bool = cfg!(feature = "releases");

#[cfg(all(windows, not(feature = "windows")))]
compile_error!("Enso Server does not build for Windows; `--features windows` builds upstream's port, unsupported");

pub(crate) fn off(what: &str) -> RpcError {
    RpcError::new("unavailable", format!("{what} is not part of Enso Server"), "")
}
