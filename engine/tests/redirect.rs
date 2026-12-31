use guard_engine::redirect::{restore_script, set_script, Saved};

fn saved(static4: &[&str], static6: &[&str]) -> Saved {
    Saved { guid: "{AB12-34}".into(), static4: static4.iter().map(|s| s.to_string()).collect(), static6: static6.iter().map(|s| s.to_string()).collect() }
}

#[test]
fn automatic_adapters_go_back_to_automatic() {
    let script = restore_script(&[saved(&[], &[])]);
    assert!(script.contains("'{AB12-34}'") && script.contains("-ResetServerAddresses"), "{script}");
    assert!(!script.contains("-ServerAddresses"));
}

#[test]
fn chosen_servers_are_put_back() {
    let script = restore_script(&[saved(&["1.1.1.1", "8.8.8.8"], &["2606:4700::1111"])]);
    assert!(script.contains("-ServerAddresses '1.1.1.1','8.8.8.8','2606:4700::1111'"), "{script}");
}

#[test]
fn redirecting_points_both_families_at_this_pc() {
    assert!(set_script(&[saved(&[], &[])]).contains("-ServerAddresses '127.0.0.1','::1'"));
}

// values come from the registry and end up in an elevated script
#[test]
fn nothing_but_addresses_and_ids_reach_the_script() {
    let script = restore_script(&[saved(&["1.1.1.1'; calc; '"], &[])]);
    assert!(!script.contains("calc"), "{script}");
    let mut odd = saved(&[], &[]);
    odd.guid = "x'; calc; '".into();
    assert!(!restore_script(&[odd]).contains("calc"));
}
