//! What the engine asks Windows to enforce. Tests use a stand-in.
use crate::model::AppInfo;
use crate::redirect::{Health, Redirector};
use crate::store::Result;
use crate::wfp::Wfp;
use std::sync::Arc;

pub trait Shield: Send {
    /// Makes these, and only these, programs unable to use the network.
    /// Returns the names of those that could not be blocked.
    fn block_apps(&self, apps: &[AppInfo]) -> Result<Vec<String>>;
    /// Sends address lookups through our filter, or puts the old servers back.
    fn filter_domains(&self, on: bool) -> Result<()>;
    /// How website blocking is doing, readable while the calls above are still running.
    fn health(&self) -> Arc<Health>;
}

/// The real thing: Windows' firewall and its DNS settings.
pub struct WindowsShield { pub firewall: Wfp, pub dns: Arc<Redirector> }

impl Shield for WindowsShield {
    fn block_apps(&self, apps: &[AppInfo]) -> Result<Vec<String>> { self.firewall.block(apps) }
    fn filter_domains(&self, on: bool) -> Result<()> { self.dns.set(on) }
    fn health(&self) -> Arc<Health> { self.dns.health() }
}
