use guard_engine::service::{delete_history, install_commands, installed_in, remove_service, valid_sid};
use std::path::Path;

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
    // the firewall has to be up before blocking can be set up
    assert!(line[0].contains("depend= BFE"));
    assert!(line.iter().any(|l| l.starts_with("failure DhurtaGuard") && l.contains("restart/")));
    // also when the engine gives up with an error, not only when it crashes
    assert!(line.iter().any(|l| l == "failureflag DhurtaGuard 1"));
    assert_eq!(line.last().unwrap(), "start DhurtaGuard");
}

#[test]
fn a_service_is_only_set_up_from_program_files() {
    let programs = Path::new(r"C:\Program Files");
    assert!(installed_in(Path::new(r"C:\Program Files\Dhurta Guard\guard-engine.exe"), programs));
    assert!(installed_in(Path::new(r"c:\program files\Dhurta Guard\guard-engine.exe"), programs));
    for elsewhere in [r"D:\Apps\Dhurta Guard\guard-engine.exe", r"C:\Program Files Fake\guard-engine.exe", r"C:\Program Files\..\Temp\guard-engine.exe"] {
        assert!(!installed_in(Path::new(elsewhere), programs), "{elsewhere}");
    }
}

#[test]
fn an_old_service_is_stopped_and_gone_before_anything_else_happens() {
    let mut asked = Vec::new();
    let (mut running, mut listed) = (2, 2);
    remove_service(&mut |args| {
        asked.push(args[0].clone());
        match args[0].as_str() {
            "query" if running > 0 => { running -= 1; (true, "STATE : 3 STOP_PENDING".into()) }
            "query" if asked.iter().any(|a| a == "delete") && listed == 0 => (false, String::new()),
            "query" => { if asked.iter().any(|a| a == "delete") { listed -= 1; } (true, "STATE : 1 STOPPED".into()) }
            _ => (true, String::new()),
        }
    });
    assert_eq!(asked.first().unwrap(), "stop");
    let deleted = asked.iter().position(|a| a == "delete").unwrap();
    assert_eq!(&asked[1..deleted], ["query", "query", "query"]);
    // waits until Windows has really forgotten it, or a new one cannot be made
    assert_eq!((running, listed), (0, 0));
    assert_eq!(asked.last().unwrap(), "query");
}

#[test]
fn deleting_history_keeps_what_is_still_needed_to_put_dns_back() {
    let folder = std::env::temp_dir().join(format!("guard-delete-{}", std::process::id()));
    std::fs::create_dir_all(folder.join(SID)).unwrap();
    std::fs::write(folder.join(SID).join("history.db"), "x").unwrap();
    std::fs::write(folder.join("dns-backup.json"), "[]").unwrap();
    delete_history(&folder);
    assert!(!folder.join(SID).exists());
    assert!(folder.join("dns-backup.json").exists());
    std::fs::remove_file(folder.join("dns-backup.json")).unwrap();
    delete_history(&folder);
    assert!(!folder.exists());
}
