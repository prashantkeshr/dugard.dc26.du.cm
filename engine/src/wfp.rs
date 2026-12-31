//! Blocks programs with the Windows Filtering Platform. The session is dynamic:
//! Windows removes every filter when this process ends, however it ends.
use crate::model::AppInfo;
use crate::store::Result;
use std::collections::HashMap;
use std::ffi::c_void;
use std::net::IpAddr;
use std::sync::{Arc, Mutex};
use windows_sys::core::GUID;
use windows_sys::Win32::Foundation::HANDLE;
use windows_sys::Win32::NetworkManagement::WindowsFilteringPlatform::*;

const SUBLAYER: GUID = GUID::from_u128(0x8c2b1f4a_6d3e_4b9a_9f21_d4a57c0e11b7);
const AUTHENTICATE_WINNT: u32 = 10;
const LAYERS: [GUID; 4] = [
    FWPM_LAYER_ALE_AUTH_CONNECT_V4, FWPM_LAYER_ALE_AUTH_CONNECT_V6,
    FWPM_LAYER_ALE_AUTH_RECV_ACCEPT_V4, FWPM_LAYER_ALE_AUTH_RECV_ACCEPT_V6,
];

/// Told which program was stopped, and where it was going.
pub type Stopped = Box<dyn Fn(&str, IpAddr) + Send + Sync>;

struct Watch { filters: Mutex<HashMap<u64, String>>, stopped: Stopped }

pub struct Wfp { engine: HANDLE, events: HANDLE, watch: Arc<Watch> }

// the handles are only used behind the engine's lock
unsafe impl Send for Wfp {}

fn wide(text: &str) -> Vec<u16> { text.encode_utf16().chain([0]).collect() }

fn check(status: u32, what: &str) -> Result<()> {
    if status == 0 { Ok(()) } else { Err(format!("Windows could not {what} (error {status:#010x})")) }
}

unsafe extern "system" fn on_event(context: *mut c_void, event: *const FWPM_NET_EVENT1) {
    if event.is_null() || (*event).r#type != FWPM_NET_EVENT_TYPE_CLASSIFY_DROP { return; }
    let watch = &*(context as *const Watch);
    let drop = (*event).Anonymous.classifyDrop;
    if drop.is_null() { return; }
    let Some(app) = watch.filters.lock().unwrap().get(&(*drop).filterId).cloned() else { return };
    let header = &(*event).header;
    // the address fields mean something only when these are set
    if header.flags & FWPM_NET_EVENT_FLAG_IP_VERSION_SET == 0 || header.flags & FWPM_NET_EVENT_FLAG_REMOTE_ADDR_SET == 0 { return; }
    let remote = match header.ipVersion {
        FWP_IP_VERSION_V4 => IpAddr::from(header.Anonymous2.remoteAddrV4.to_be_bytes()),
        _ => IpAddr::from(header.Anonymous2.remoteAddrV6.byteArray16),
    };
    (watch.stopped)(&app, remote);
}

impl Wfp {
    pub fn open(stopped: Stopped) -> Result<Wfp> {
        let watch = Arc::new(Watch { filters: Mutex::default(), stopped });
        unsafe {
            let mut session: FWPM_SESSION0 = std::mem::zeroed();
            session.flags = FWPM_SESSION_FLAG_DYNAMIC;
            let mut engine: HANDLE = std::ptr::null_mut();
            check(FwpmEngineOpen0(std::ptr::null(), AUTHENTICATE_WINNT, std::ptr::null(), &session, &mut engine), "open the firewall")?;
            let mut name = wide("Dhurta Guard");
            let mut sublayer: FWPM_SUBLAYER0 = std::mem::zeroed();
            sublayer.subLayerKey = SUBLAYER;
            sublayer.displayData.name = name.as_mut_ptr();
            sublayer.weight = 0xffff;
            check(FwpmSubLayerAdd0(engine, &sublayer, std::ptr::null_mut()), "prepare the firewall")?;
            // without this list of dropped connections blocking still works, so failure is not fatal
            let subscription: FWPM_NET_EVENT_SUBSCRIPTION0 = std::mem::zeroed();
            let mut events: HANDLE = std::ptr::null_mut();
            let context = Arc::as_ptr(&watch) as *const c_void;
            if FwpmNetEventSubscribe0(engine, &subscription, Some(on_event), context, &mut events) != 0 {
                events = std::ptr::null_mut();
            }
            Ok(Wfp { engine, events, watch })
        }
    }

    /// Replaces every filter in one step, so nothing is half applied.
    pub fn block(&self, apps: &[AppInfo]) -> Result<Vec<String>> {
        unsafe {
            check(FwpmTransactionBegin0(self.engine, 0), "change the firewall")?;
            let (mut added, mut missed) = (HashMap::new(), Vec::new());
            let result = self.replace(apps, &mut added, &mut missed).and_then(|_| check(FwpmTransactionCommit0(self.engine), "change the firewall"));
            match result {
                Ok(()) => { *self.watch.filters.lock().unwrap() = added; Ok(missed) }
                Err(e) => { FwpmTransactionAbort0(self.engine); Err(e) }
            }
        }
    }

    unsafe fn replace(&self, apps: &[AppInfo], added: &mut HashMap<u64, String>, missed: &mut Vec<String>) -> Result<()> {
        let old: Vec<u64> = self.watch.filters.lock().unwrap().keys().copied().collect();
        for id in old { check(FwpmFilterDeleteById0(self.engine, id), "remove a block")?; }
        let mut name = wide("Dhurta Guard block");
        for app in apps {
            let path = wide(&app.path);
            let mut blob: *mut FWP_BYTE_BLOB = std::ptr::null_mut();
            // an uninstalled or updated program has no file, and so nothing to block
            if FwpmGetAppIdFromFileName0(path.as_ptr(), &mut blob) != 0 { missed.push(app.name.clone()); continue; }
            let mut conditions: [FWPM_FILTER_CONDITION0; 2] = std::mem::zeroed();
            conditions[0].fieldKey = FWPM_CONDITION_ALE_APP_ID;
            conditions[0].matchType = FWP_MATCH_EQUAL;
            conditions[0].conditionValue.r#type = FWP_BYTE_BLOB_TYPE;
            conditions[0].conditionValue.Anonymous.byteBlob = blob;
            // traffic inside this PC carries on
            conditions[1].fieldKey = FWPM_CONDITION_FLAGS;
            conditions[1].matchType = FWP_MATCH_FLAGS_NONE_SET;
            conditions[1].conditionValue.r#type = FWP_UINT32;
            conditions[1].conditionValue.Anonymous.uint32 = FWP_CONDITION_FLAG_IS_LOOPBACK;
            let mut failed = 0;
            for layer in LAYERS {
                let mut filter: FWPM_FILTER0 = std::mem::zeroed();
                filter.displayData.name = name.as_mut_ptr();
                filter.layerKey = layer;
                filter.subLayerKey = SUBLAYER;
                filter.weight.r#type = FWP_EMPTY;
                filter.numFilterConditions = conditions.len() as u32;
                filter.filterCondition = conditions.as_mut_ptr();
                filter.action.r#type = FWP_ACTION_BLOCK;
                let mut id = 0u64;
                let status = FwpmFilterAdd0(self.engine, &filter, std::ptr::null_mut(), &mut id);
                if status == 0 { added.insert(id, app.id.clone()); } else { failed = status; }
            }
            FwpmFreeMemory0((&mut blob as *mut *mut FWP_BYTE_BLOB).cast());
            check(failed, &format!("block {}", app.name))?;
        }
        Ok(())
    }
}

impl Drop for Wfp {
    fn drop(&mut self) {
        unsafe {
            if !self.events.is_null() { FwpmNetEventUnsubscribe0(self.engine, self.events); }
            FwpmEngineClose0(self.engine);
        }
    }
}
