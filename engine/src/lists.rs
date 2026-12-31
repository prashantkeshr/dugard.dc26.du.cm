//! Short built-in blocklists. A name also covers everything under it.
use std::collections::HashSet;

pub struct List { pub id: &'static str, pub name: &'static str, pub kind: &'static str, pub domains: &'static [&'static str] }

pub const LISTS: [List; 3] = [
    List { id: "trackers", name: "Ads and trackers", kind: "trackers", domains: &[
        "doubleclick.net", "googlesyndication.com", "googleadservices.com", "adservice.google.com", "google-analytics.com",
        "app-measurement.com", "scorecardresearch.com", "quantserve.com", "adnxs.com", "criteo.com", "criteo.net",
        "taboola.com", "outbrain.com", "hotjar.com", "mouseflow.com", "crazyegg.com", "fullstory.com", "mixpanel.com",
        "amplitude.com", "appsflyer.com", "adjust.com", "moatads.com", "rubiconproject.com", "pubmatic.com", "openx.net",
        "casalemedia.com", "amazon-adsystem.com", "ads-twitter.com", "analytics.tiktok.com", "chartbeat.com",
    ] },
    List { id: "telemetry-apps", name: "App telemetry", kind: "telemetry", domains: &[
        "browser-intake-datadoghq.com", "logs.datadoghq.com", "ingest.sentry.io", "notify.bugsnag.com",
        "sessions.bugsnag.com", "api.segment.io", "events.gfe.nvidia.com", "telemetry.gfe.nvidia.com",
        "dc.services.visualstudio.com",
    ] },
    List { id: "telemetry-windows", name: "Windows telemetry", kind: "telemetry", domains: &[
        "events.data.microsoft.com", "vortex.data.microsoft.com", "vortex-win.data.microsoft.com",
        "telemetry.microsoft.com", "settings-win.data.microsoft.com",
    ] },
];

/// The domains of the chosen lists, for quick lookups.
pub fn domains(enabled: &[String]) -> HashSet<&'static str> {
    LISTS.iter().filter(|l| enabled.iter().any(|id| id == l.id)).flat_map(|l| l.domains.iter().copied()).collect()
}

/// Whether `name` or a parent of it is in the set.
pub fn covers(domains: &HashSet<&'static str>, name: &str) -> bool {
    let name = name.trim_end_matches('.').to_ascii_lowercase();
    std::iter::successors(Some(name.as_str()), |n| n.split_once('.').map(|(_, rest)| rest)).any(|n| domains.contains(n))
}

pub fn list_of(name: &str) -> Option<&'static str> {
    LISTS.iter().find(|l| covers(&l.domains.iter().copied().collect(), name)).map(|l| l.id)
}
