use guard_engine::procs;

#[test]
fn finds_this_program() {
    let me = procs::resolve(std::process::id());
    assert!(me.path.to_lowercase().ends_with(".exe"), "{me:?}");
    assert!(me.name.starts_with("procs"));
    assert_eq!(me.id, me.path.to_lowercase());
    // the engine never blocks itself: it forwards the address lookups
    assert!(me.protected_reason.as_deref().unwrap().contains("Dhurta Guard"));
    assert!(!me.system);
}

#[test]
fn reads_company_and_marks_windows_programs() {
    let info = procs::describe(&format!(r"{}\explorer.exe", std::env::var("SystemRoot").unwrap()), vec![]);
    assert_eq!(info.publisher.as_deref(), Some("Microsoft Corporation"));
    assert!(info.system);
    assert_eq!(info.name, "Windows Explorer");
}

#[test]
fn service_hosts_are_told_apart() {
    let dns = procs::describe(r"C:\Windows\System32\svchost.exe", vec!["Dnscache".into()]);
    let bits = procs::describe(r"C:\Windows\System32\svchost.exe", vec!["BITS".into()]);
    assert_ne!(dns.id, bits.id);
    assert_eq!(dns.name, "Windows service: Dnscache");
    // single services cannot be blocked yet, and the reason says which is which
    assert!(dns.protected_reason.as_deref().unwrap().contains("Windows needs"));
    assert!(bits.protected_reason.as_deref().unwrap().contains("not supported yet"));
}

#[test]
fn processes_that_cannot_be_opened_are_not_guessed() {
    assert_eq!(procs::resolve(4).name, "Windows kernel");
    assert_eq!(procs::resolve(u32::MAX - 3).name, "Unknown program");
}
