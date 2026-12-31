//! Dhurta Guard's engine: it measures, records and, as administrator, blocks.
use guard_engine::api::Engine;
use guard_engine::redirect::{self, Health, Redirector, Windows};
use guard_engine::shield::WindowsShield;
use guard_engine::store::Store;
use guard_engine::wfp::Wfp;
use guard_engine::{capture, etw, pipe, procs, secure, system, web};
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

/// Ctrl+C, closing the console, signing out and shutting down all count.
async fn stopped() -> Result<(), String> {
    use tokio::signal::windows::{ctrl_break, ctrl_c, ctrl_close, ctrl_logoff, ctrl_shutdown};
    let failed = |e: std::io::Error| e.to_string();
    let (mut c, mut brk, mut close) = (ctrl_c().map_err(failed)?, ctrl_break().map_err(failed)?, ctrl_close().map_err(failed)?);
    let (mut logoff, mut down) = (ctrl_logoff().map_err(failed)?, ctrl_shutdown().map_err(failed)?);
    tokio::select! { _ = c.recv() => {}, _ = brk.recv() => {}, _ = close.recv() => {}, _ = logoff.recv() => {}, _ = down.recv() => {} }
    Ok(())
}

/// Commands that only put DNS back: by hand, or from the helper that watches the engine.
fn repair() -> Option<Result<(), String>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let folder = || secure::data_folder(etw::is_elevated(), None);
    match args.first().map(String::as_str) {
        Some("--restore-dns") => Some(folder().and_then(|f| redirect::restore(&machine_folder(&f), &Windows::default()))),
        Some("--watch") => Some(args.get(1).and_then(|p| p.parse().ok()).ok_or_else(|| "Which process?".to_string())
            .and_then(|pid| redirect::watch(pid, &machine_folder(&folder()?)))),
        _ => None,
    }
}

/// DNS belongs to the whole PC, so its backup sits above the per-user folder.
fn machine_folder(data: &std::path::Path) -> PathBuf {
    if etw::is_elevated() { data.parent().unwrap_or(data).to_path_buf() } else { data.to_path_buf() }
}

#[tokio::main]
async fn main() {
    let outcome = match repair() { Some(done) => done, None => run().await };
    if let Err(problem) = outcome {
        eprintln!("{problem}");
        std::process::exit(1);
    }
}

async fn run() -> Result<(), String> {
    // taking the pipe first also proves no other engine is running
    let server = pipe::bind(pipe::PIPE)?;
    // per user, and writable by administrators only when the engine is elevated
    let folder = secure::data_folder(etw::is_elevated(), chosen_folder())?;
    // a previous run may have ended before it could put DNS back
    if etw::is_elevated() {
        if let Err(problem) = redirect::restore(&machine_folder(&folder), &Windows::default()) { eprintln!("{problem}"); }
    }
    let store = Store::open(&folder.join("history.db"))?;
    let engine = Arc::new(Engine::new(store, Box::new(procs::resolve), system::local_addresses()));

    let dns = if etw::is_elevated() {
        shield(&engine, machine_folder(&folder)).map_err(|problem| eprintln!("Blocking is not available: {problem}")).ok()
    } else {
        None
    };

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
    match web.link() {
        Ok(link) => println!("Open in your browser (the link works once):\n  {link}"),
        Err(off) => println!("{off}"),
    }
    println!("Dhurta Guard engine is running. Press Ctrl+C to stop.");

    // on its own thread: changing Windows' settings takes seconds
    if let Some(dns) = dns {
        let retrying = engine.clone();
        std::thread::spawn(move || loop {
            std::thread::sleep(Duration::from_secs(10));
            dns.maintain();
            retrying.retry_blocks();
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

    tokio::spawn(pipe::serve(engine.clone(), pipe::PIPE.to_string(), server));
    stopped().await?;
    engine.release();
    Ok(())
}
