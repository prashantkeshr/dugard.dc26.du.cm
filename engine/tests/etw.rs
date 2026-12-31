use guard_engine::api::Engine;
use guard_engine::store::Store;
use std::sync::Arc;

#[test]
fn without_administrator_rights_capture_says_so() {
    if guard_engine::etw::is_elevated() { return; }
    let engine = Arc::new(Engine::new(Store::memory().unwrap(), Box::new(|_| Default::default()), vec![]));
    let error = guard_engine::etw::start(engine).err().expect("must not pretend to capture");
    assert!(error.contains("administrator"), "{error}");
}
