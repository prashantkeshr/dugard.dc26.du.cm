//! Dhurta Guard's engine: it measures, records and, as administrator, blocks.
use guard_engine::api::Engine;
use guard_engine::redirect::{self, Health, Redirector, Windows};
use guard_engine::shield::WindowsShield;
use guard_engine::store::Store;
use guard_engine::wfp::Wfp;
use guard_engine::{capture, etw, pipe, procs, secure, service, system, web};
use tokio::sync::oneshot;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

const WEB_PORT: u16 = 19301;

fn chosen_folder() -> Option<String> {
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--data" { return args.next(); }
    }
    None
}

/// Gives the engine its means to block. Callbacks hold it weakly so it can still be dropped.
fn shield(engine: &Arc<Engine>, folder: PathBuf) -> Result<Arc<Redirector>, String> {
    let seen = Arc::downgrade(engine);
    let firewall = Wfp::open(Box::new(move |app, address| {
        if let Some(engine) = seen.upgrade() { engine.blocked_app(app, address, web::now_ms()); }
    }))?;
    let asked = Arc::downgrade(engine);
    let windows = Windows::new(Arc::new(move |name: &str| {
        let Some(engine) = asked.upgrade() else { return false };
        let refuse = engine.blocks_domain(name);
        if refuse { engine.blocked_domain(name, web::now_ms()); }
        refuse
    }));
    let dns = Arc::new(Redirector::new(folder, Box::new(windows), Arc::new(Health::default())));
    engine.set_shield(Box::new(WindowsShield { firewall, dns: dns.clone() }));
    Ok(dns)
}

/// Everything but running the engine from a console.
fn command() -> Option<Result<(), String>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let folder = || secure::data_folder(etw::is_elevated(), None);
    match args.first().map(String::as_str) {
        Some("--restore-dns") => Some(folder().and_then(|f| redirect::restore(&machine_folder(&f), &Windows::default()))),
        Some("--watch") => Some(args.get(1).and_then(|p| p.parse().ok()).ok_or_else(|| "Which process?".to_string())
            .and_then(|pid| redirect::watch(pid, &machine_folder(&folder()?)))),
        Some("install-service") => Some(require_administrator().and_then(|_| service::install(&secure::current_user_sid()?))),
        Some("uninstall-service") => Some(require_administrator().and_then(|_| service::uninstall(args.get(1).is_some_and(|a| a == "--delete-history")))),
        Some("service") => Some(match (args.get(1).map(String::as_str), args.get(2)) {
            (Some("--user"), Some(user)) => service::host(user.clone(), as_service),
            _ => Err("Which user?".into()),
        }),
        _ => None,
    }
}

fn require_administrator() -> Result<(), String> {
    if etw::is_elevated() { Ok(()) } else { Err("Run this as administrator".into()) }
}

fn as_service(user: String, stop: oneshot::Receiver<()>) -> Result<(), String> {
    let runtime = tokio::runtime::Runtime::new().map_err(|e| e.to_string())?;
    runtime.block_on(run(Some(user), async move { let _ = stop.await; Ok(()) }))
}

/// DNS belongs to the whole PC, so its backup sits above the per-user folder.
fn machine_folder(data: &std::path::Path) -> PathBuf {
    if etw::is_elevated() { data.parent().unwrap_or(data).to_path_buf() } else { data.to_path_buf() }
}

/// Ctrl+C, closing the console, signing out and shutting down all count.
async fn stopped() -> Result<(), String> {
    use tokio::signal::windows::{ctrl_break, ctrl_c, ctrl_close, ctrl_logoff, ctrl_shutdown};
    let failed = |e: std::io::Error| e.to_string();
    let (mut c, mut brk, mut close) = (ctrl_c().map_err(failed)?, ctrl_break().map_err(failed)?, ctrl_close().map_err(failed)?);
    let (mut logoff, mut down) = (ctrl_logoff().map_err(failed)?, ctrl_shutdown().map_err(failed)?);
    tokio::select! { _ = c.recv() => {}, _ = brk.recv() => {}, _ = close.recv() => {}, _ = logoff.recv() => {}, _ = down.recv() => {} }
    Ok(())
}

fn main() {
    let outcome = match command() {
        Some(done) => done,
        None => tokio::runtime::Runtime::new().map_err(|e| e.to_string()).and_then(|r| r.block_on(run(None, stopped()))),
    };
    if let Err(problem) = outcome {
        eprintln!("{problem}");
        std::process::exit(1);
    }
}

/// `service_user` is set when Windows runs us; otherwise we serve whoever started us.
async fn run(service_user: Option<String>, stop: impl std::future::Future<Output = Result<(), String>>) -> Result<(), String> {
    let user = match &service_user { Some(user) => user.clone(), None => secure::current_user_sid()? };
    // taking the pipe first also proves no other engine is running
    let server = pipe::bind_for(pipe::PIPE, &user)?;
    // per user, and writable by administrators only when the engine is elevated
    let chosen = if service_user.is_some() { None } else { chosen_folder() };
    let folder = secure::data_folder_for(etw::is_elevated(), chosen, &user)?;
    if service_user.is_some() { service::log_to(&folder.join("engine.log")); }
    // a previous run may have ended before it could put DNS back
    if etw::is_elevated() {
        if let Err(problem) = redirect::restore(&machine_folder(&folder), &Windows::default()) { eprintln!("{problem}"); }
    }
    let store = Store::open(&folder.join("history.db"))?;
    let engine = Arc::new(Engine::new(store, Box::new(procs::resolve), system::local_addresses()));

    let elevated = etw::is_elevated();
    let start_shield = {
        let (engine, folder) = (engine.clone(), machine_folder(&folder));
        move || shield(&engine, folder.clone()).map_err(|problem| eprintln!("Blocking is not available: {problem}")).ok()
    };
    let dns = if elevated { start_shield() } else { None };

    // until the session is up, nothing counts as measured
    engine.set_problem("Measuring is starting");
    let capturing = engine.clone();
    std::thread::spawn(move || loop {
        capture::cycle(&capturing, || etw::start(capturing.clone()));
        if let Some(problem) = capturing.problem() { println!("{problem}"); }
        std::thread::sleep(Duration::from_secs(5));
    });

    let web = web::start(engine.clone(), WEB_PORT).or_else(|_| web::start(engine.clone(), 0))?;
    let linker = web.clone();
    engine.set_web_link(Box::new(move || linker.link()));
    if service_user.is_none() { match web.link() {
        Ok(link) => println!("Open in your browser (the link works once):\n  {link}"),
        Err(off) => println!("{off}"),
    } }
    println!("Dhurta Guard engine is running.");

    // on its own thread: changing Windows' settings takes seconds
    if elevated {
        let retrying = engine.clone();
        std::thread::spawn(move || {
            let mut dns = dns;
            loop {
                std::thread::sleep(Duration::from_secs(10));
                // at boot the firewall may not be ready yet: keep asking
                match &dns {
                    Some(dns) => { dns.maintain(); retrying.retry_blocks(); }
                    None => dns = start_shield(),
                }
            }
        });
    }

    let ticking = engine.clone();
    std::thread::spawn(move || {
        let mut seconds: u64 = 0;
        loop {
            let now = web::now_ms();
            if seconds % 2 == 0 {
                for (pid, remote) in system::tcp_connections() { ticking.on_connection(pid, remote, now); }
            }
            if seconds % 10 == 0 { ticking.refresh(now); }
            if seconds % 30 == 0 { ticking.set_locals(system::local_addresses()); }
            if seconds % 3600 == 0 { ticking.tidy(now); }
            ticking.tick(now);
            seconds += 1;
            std::thread::sleep(Duration::from_secs(1));
        }
    });

    tokio::spawn(pipe::serve_for(engine.clone(), pipe::PIPE.to_string(), user, server));
    stop.await?;
    engine.release();
    Ok(())
}
