use guard_engine::service::{install_commands, valid_sid};

const SID: &str = "S-1-5-21-1111111111-222222222-3333333333-1001";

#[test]
fn only_a_real_user_id_is_accepted() {
    assert!(valid_sid(SID));
    for bad in ["", "S-1", "bob", "S-1-5-21-1)(A;;GA;;;WD", r"S-1-5-..\..\x"] {
        assert!(!valid_sid(bad), "{bad}");
    }
}

#[test]
fn the_service_starts_with_windows_and_restarts_after_a_crash() {
    let commands = install_commands(r"C:\Program Files\Dhurta Guard\guard-engine.exe", SID);
    let line: Vec<String> = commands.iter().map(|c| c.join(" ")).collect();
    assert!(line[0].starts_with("create DhurtaGuard binPath= \"C:\\Program Files\\Dhurta Guard\\guard-engine.exe\" service --user S-1-5-21"), "{}", line[0]);
    assert!(line[0].contains("start= auto"));
    assert!(line.iter().any(|l| l.starts_with("failure DhurtaGuard") && l.contains("restart/")));
    // also when the engine gives up with an error, not only when it crashes
    assert!(line.iter().any(|l| l == "failureflag DhurtaGuard 1"));
    assert_eq!(line.last().unwrap(), "start DhurtaGuard");
}
