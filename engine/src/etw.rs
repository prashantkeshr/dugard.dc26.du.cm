//! Windows event tracing: bytes per process, and which names resolve to which addresses.
use crate::api::Engine;
use crate::store::Result;
use crate::web::now_ms;
use ferrisetw::parser::Parser;
use ferrisetw::provider::Provider;
use ferrisetw::schema_locator::SchemaLocator;
use ferrisetw::trace::{TraceBuilder, TraceTrait, UserTrace};
use crate::capture::Wait;
use ferrisetw::EventRecord;
use std::net::IpAddr;
use std::sync::Arc;
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
use windows_sys::Win32::Security::{GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY};
use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

const SESSION: &str = "DhurtaGuard";
const KERNEL_NETWORK: u128 = 0x7DD42A49_5329_4832_8DFD_43D979153A88;
const DNS_CLIENT: u128 = 0x1C95126E_7EEA_49A9_A3FE_A378B03DDB4D;

pub fn is_elevated() -> bool {
    unsafe {
        let mut token: HANDLE = std::ptr::null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 { return false; }
        let mut elevation = TOKEN_ELEVATION { TokenIsElevated: 0 };
        let mut used = 0;
        let ok = GetTokenInformation(token, TokenElevation, (&mut elevation as *mut TOKEN_ELEVATION).cast(), size_of::<TOKEN_ELEVATION>() as u32, &mut used);
        CloseHandle(token);
        ok != 0 && elevation.TokenIsElevated != 0
    }
}

/// (sends, protocol) for the Kernel-Network data events, IPv4 then IPv6.
fn kind(event: u16) -> Option<(bool, &'static str)> {
    match event {
        10 | 26 => Some((true, "tcp")),
        11 | 27 => Some((false, "tcp")),
        42 | 58 => Some((true, "udp")),
        43 | 59 => Some((false, "udp")),
        _ => None,
    }
}

fn network(engine: &Engine, record: &EventRecord, schemas: &SchemaLocator) {
    let Some((sends, protocol)) = kind(record.event_id()) else { return };
    let Ok(schema) = schemas.event_schema(record) else { return };
    let fields = Parser::create(record, &schema);
    let (Ok(pid), Ok(size), Ok(source), Ok(destination), Ok(source_port), Ok(destination_port)) = (
        fields.try_parse::<u32>("PID"), fields.try_parse::<u32>("size"),
        fields.try_parse::<IpAddr>("saddr"), fields.try_parse::<IpAddr>("daddr"),
        fields.try_parse::<u16>("sport"), fields.try_parse::<u16>("dport"),
    ) else { return };
    // ports arrive in network byte order
    let source = (source.to_canonical(), u16::from_be(source_port));
    let destination = (destination.to_canonical(), u16::from_be(destination_port));
    if sends { engine.on_send(pid, protocol, size, source, destination, now_ms()) }
    else { engine.on_recv(pid, protocol, size, source, destination, now_ms()) }
}

fn dns(engine: &Engine, record: &EventRecord, schemas: &SchemaLocator) {
    if record.event_id() != 3008 { return; }
    let Ok(schema) = schemas.event_schema(record) else { return };
    let fields = Parser::create(record, &schema);
    if let (Ok(name), Ok(results)) = (fields.try_parse::<String>("QueryName"), fields.try_parse::<String>("QueryResults")) {
        engine.on_dns(&name, &results);
    }
}

/// Starts a session; the returned function blocks until Windows ends it.
pub fn start(engine: Arc<Engine>) -> Result<Wait<'static>> {
    if !is_elevated() { return Err("Run Dhurta Guard's engine as administrator to measure traffic".into()); }
    let traffic = engine.clone();
    let network_events = Provider::by_guid(KERNEL_NETWORK)
        .add_callback(move |record: &EventRecord, schemas: &SchemaLocator| network(&traffic, record, schemas))
        .build();
    let dns_events = Provider::by_guid(DNS_CLIENT)
        .add_callback(move |record: &EventRecord, schemas: &SchemaLocator| dns(&engine, record, schemas))
        .build();
    let builder: TraceBuilder<UserTrace> = UserTrace::new();
    // a session left behind by a crashed engine has our name, so take it over
    builder.named(SESSION.to_string()).stop_if_exist(true).enable(network_events).enable(dns_events)
        .start()
        .map(|(session, handle)| Box::new(move || {
            let _ = UserTrace::process_from_handle(handle);
            drop(session);
        }) as Wait<'static>)
        .map_err(|e| format!("Windows refused to start measuring: {e:?}"))
}
