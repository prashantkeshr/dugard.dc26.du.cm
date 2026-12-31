//! What the engine asks Windows to enforce. Tests use a stand-in.
use crate::model::AppInfo;
use crate::redirect::Redirector;
use crate::store::Result;
use crate::wfp::Wfp;
use std::sync::Arc;

pub trait Shield: Send {
    /// Makes these, and only these, programs unable to use the network.
    fn block_apps(&self, apps: &[AppInfo]) -> Result<()>;
    /// Sends address lookups through our filter, or puts the old servers back.
    fn filter_domains(&self, on: bool) -> Result<()>;
    /// True while a VPN answers lookups past the filter.
    fn vpn_overrides(&self) -> bool;
}

/// The real thing: Windows' firewall and its DNS settings.
pub struct WindowsShield { pub firewall: Wfp, pub dns: Arc<Redirector> }

impl Shield for WindowsShield {
    fn block_apps(&self, apps: &[AppInfo]) -> Result<()> { self.firewall.block(apps) }
    fn filter_domains(&self, on: bool) -> Result<()> { self.dns.set(on) }
    fn vpn_overrides(&self) -> bool { self.dns.vpn_overrides() }
}
