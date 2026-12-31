//! The DNS safety rules, against a stand-in for Windows.
use guard_engine::redirect::{self, Adapter, Health, Host, Redirector, Saved};
use std::net::{IpAddr, SocketAddr};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

fn ip(s: &str) -> IpAddr { s.parse().unwrap() }

#[derive(Default)]
struct World {
    adapters: Vec<Adapter>,
    scripts: Vec<String>,
    upstream_up: bool,
    listening: bool,
    /// adapters whose settings Windows will not change
    stuck: Vec<String>,
}

#[derive(Clone)]
struct Fake(Arc<Mutex<World>>);
struct Listening(Fake);
impl redirect::Listener for Listening { fn set_upstreams(&self, _: Vec<SocketAddr>) {} }
impl Drop for Listening { fn drop(&mut self) { self.0 .0.lock().unwrap().listening = false; } }

const HOME: &str = "{aa}";
const USB: &str = "{bb}";

fn adapter(guid: &str, dns: &[&str]) -> Adapter {
    Adapter { guid: guid.into(), physical: true, up: true, gateway: true, dns: dns.iter().map(|s| ip(s)).collect() }
}

impl Host for Fake {
    fn adapters(&self) -> Vec<Adapter> { self.0.lock().unwrap().adapters.clone() }
    fn settings(&self, guid: &str) -> Option<Saved> { Some(Saved { guid: guid.into(), static4: vec![], static6: vec![] }) }
    fn dhcp(&self, _: &str) -> Vec<IpAddr> { vec![] }
    /// Applies what the script would: per adapter, loopback or back to the router.
    fn run(&self, script: &str) -> Result<(), String> {
        let mut world = self.0.lock().unwrap();
        world.scripts.push(script.to_string());
        if script.contains("ScheduledTask") { return Ok(()); }
        let restoring = script.contains("-ResetServerAddresses");
        let stuck = world.stuck.clone();
        for a in world.adapters.iter_mut() {
            if !script.contains(&format!("'{}'", a.guid)) || stuck.contains(&a.guid) { continue; }
            a.dns = if restoring { vec![ip("192.168.1.1")] } else { vec![ip("127.0.0.1"), ip("::1")] };
        }
        Ok(())
    }
    fn healthy(&self, server: SocketAddr) -> bool {
        let world = self.0.lock().unwrap();
        world.upstream_up && (!server.ip().is_loopback() || world.listening)
    }
    fn listen(&self, _: Vec<SocketAddr>) -> Result<Box<dyn redirect::Listener>, String> {
        self.0.lock().unwrap().listening = true;
        Ok(Box::new(Listening(self.clone())))
    }
    fn watch_self(&self) -> Result<(), String> { Ok(()) }
}

fn setup(name: &str, adapters: Vec<Adapter>) -> (Fake, PathBuf, Redirector) {
    let folder = std::env::temp_dir().join(format!("guard-safety-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let fake = Fake(Arc::new(Mutex::new(World { adapters, upstream_up: true, ..Default::default() })));
    let redirector = Redirector::new(folder.clone(), Box::new(fake.clone()), Arc::new(Health::default()));
    (fake, folder, redirector)
}
fn home() -> Adapter { adapter(HOME, &["192.168.1.1"]) }
fn dns(fake: &Fake, guid: &str) -> Vec<IpAddr> { fake.adapters().into_iter().find(|a| a.guid == guid).unwrap().dns }
fn here(fake: &Fake, guid: &str) -> bool { dns(fake, guid).iter().any(|d| d.is_loopback()) }

#[test]
fn on_then_off_leaves_things_as_they_were() {
    let (fake, folder, r) = setup("onoff", vec![home()]);
    r.set(true).unwrap();
    assert!(here(&fake, HOME) && folder.join("dns-backup.json").exists());
    r.set(false).unwrap();
    assert_eq!(dns(&fake, HOME), [ip("192.168.1.1")]);
    assert!(!folder.join("dns-backup.json").exists() && !fake.0.lock().unwrap().listening);
}

#[test]
fn an_unplugged_adapter_does_not_stop_the_others_and_is_remembered() {
    let (fake, folder, r) = setup("unplug", vec![home(), adapter(USB, &["10.0.0.1"])]);
    r.set(true).unwrap();
    let usb = fake.0.lock().unwrap().adapters.pop().unwrap();
    r.set(false).unwrap();
    assert!(!here(&fake, HOME));
    assert!(std::fs::read_to_string(folder.join("dns-backup.json")).unwrap().contains(USB));
    // switching on again must not forget it
    r.set(true).unwrap();
    assert!(std::fs::read_to_string(folder.join("dns-backup.json")).unwrap().contains(USB));
    fake.0.lock().unwrap().adapters.push(usb);
    r.set(false).unwrap();
    assert!(!here(&fake, USB) && !folder.join("dns-backup.json").exists());
}

#[test]
fn an_adapter_windows_will_not_change_keeps_the_filter_answering() {
    let (fake, folder, r) = setup("stuck", vec![home()]);
    r.set(true).unwrap();
    fake.0.lock().unwrap().stuck = vec![HOME.into()];
    assert!(r.set(false).is_err());
    assert!(fake.0.lock().unwrap().listening && folder.join("dns-backup.json").exists());
}

#[test]
fn servers_the_user_chose_meanwhile_are_left_alone() {
    let (fake, _, r) = setup("chose", vec![home()]);
    r.set(true).unwrap();
    fake.0.lock().unwrap().adapters[0].dns = vec![ip("9.9.9.9")];
    r.maintain();
    r.maintain();
    assert_eq!(dns(&fake, HOME), [ip("9.9.9.9")]);
    r.set(false).unwrap();
    assert_eq!(dns(&fake, HOME), [ip("9.9.9.9")]);
}

#[test]
fn a_dead_upstream_hands_dns_back_and_filtering_returns_with_the_network() {
    let (fake, _, r) = setup("dead", vec![home()]);
    r.set(true).unwrap();
    fake.0.lock().unwrap().upstream_up = false;
    r.maintain();
    assert!(here(&fake, HOME), "one missed answer is not enough");
    r.maintain();
    assert!(!here(&fake, HOME));
    assert!(r.health().problem().unwrap().contains("Website blocking"));
    r.maintain();
    assert!(!here(&fake, HOME));
    fake.0.lock().unwrap().upstream_up = true;
    r.maintain();
    assert!(here(&fake, HOME));
    assert_eq!(r.health().problem(), None);
}

#[test]
fn a_damaged_backup_still_gets_dns_back() {
    let (fake, folder, _r) = setup("damaged", vec![adapter(HOME, &["127.0.0.1", "::1"])]);
    std::fs::write(folder.join("dns-backup.json"), b"{half").unwrap();
    redirect::restore(&folder, &fake).unwrap();
    assert!(!here(&fake, HOME));
}

#[test]
fn without_a_backup_nothing_is_touched() {
    let (fake, folder, _r) = setup("none", vec![adapter(HOME, &["127.0.0.1", "::1"])]);
    redirect::restore(&folder, &fake).unwrap();
    assert!(fake.0.lock().unwrap().scripts.is_empty());
}

#[test]
fn the_start_up_task_covers_batteries_sign_in_and_retries() {
    let saved = [Saved { guid: HOME.into(), static4: vec![], static6: vec![] }];
    let task = redirect::task_script(&saved);
    for part in ["-AtStartup", "-AtLogOn", "-AllowStartIfOnBatteries", "-DontStopIfGoingOnBatteries", "-StartWhenAvailable"] {
        assert!(task.contains(part), "{part}");
    }
    let inside = redirect::startup_script(&saved);
    assert!(inside.contains("Get-Process -Name guard-engine") && inside.contains("Start-Sleep"));
    let unregister = inside.find("Unregister-ScheduledTask").unwrap();
    assert!(inside[..unregister].contains("$left -eq 0"), "only once nothing points here");
}

// read-only: Windows parses every script and finds the commands with the trimmed environment
#[test]
fn the_scripts_are_valid_powershell() {
    let saved = [Saved { guid: "{ab}".into(), static4: vec!["1.1.1.1".into()], static6: vec![] }];
    for script in [redirect::set_script(&saved), redirect::restore_script(&saved), redirect::startup_script(&saved), redirect::task_script(&saved)] {
        let check = format!("$e=$null; [void][System.Management.Automation.Language.Parser]::ParseInput(@'\n{script}\n'@, [ref]$null, [ref]$e); if ($e) {{ throw $e[0].Message }}");
        redirect::powershell_run(&check).unwrap();
    }
    redirect::powershell_run("Get-Command Get-NetAdapter, Get-DnsClientServerAddress, Set-DnsClientServerAddress, Register-ScheduledTask, Clear-DnsClientCache | Out-Null; New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -StartWhenAvailable | Out-Null; New-ScheduledTaskTrigger -AtLogOn | Out-Null").unwrap();
}
