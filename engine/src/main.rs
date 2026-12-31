//! Dhurta Guard's engine, read-only: it measures and records, and blocks nothing.
use guard_engine::api::Engine;
use guard_engine::store::Store;
use guard_engine::{etw, pipe, procs, system, web};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

const WEB_PORT: u16 = 19301;

fn data_folder() -> PathBuf {
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--data" { if let Some(folder) = args.next() { return folder.into(); } }
    }
    // per user, so one person's history is not readable by others on the PC
    PathBuf::from(std::env::var("LOCALAPPDATA").unwrap_or_else(|_| ".".into())).join("Dhurta Guard")
}

#[tokio::main]
async fn main() {
    if let Err(problem) = run().await {
        eprintln!("{problem}");
        std::process::exit(1);
    }
}

async fn run() -> Result<(), String> {
    // taking the pipe first also proves no other engine is running
    let server = pipe::bind(pipe::PIPE)?;
    let folder = data_folder();
    std::fs::create_dir_all(&folder).map_err(|e| format!("Cannot create {}: {e}", folder.display()))?;
    let store = Store::open(&folder.join("history.db"))?;
    let engine = Arc::new(Engine::new(store, Box::new(procs::resolve), system::local_addresses()));

    let _capture = match etw::start(engine.clone()) {
        Ok(session) => Some(session),
        Err(problem) => { engine.set_problem(&problem); println!("{problem}"); None }
    };

    let web = web::start(engine.clone(), WEB_PORT).or_else(|_| web::start(engine.clone(), 0))?;
    let linker = web.clone();
    engine.set_web_link(Box::new(move || linker.link()));
    match web.link() {
        Ok(link) => println!("Open in your browser (the link works once):\n  {link}"),
        Err(off) => println!("{off}"),
    }
    println!("Dhurta Guard engine is running. Press Ctrl+C to stop.");

    let ticking = engine.clone();
    std::thread::spawn(move || {
        let mut seconds: u64 = 0;
        loop {
            let now = web::now_ms();
            if seconds % 2 == 0 {
                for (pid, remote) in system::tcp_connections() { ticking.on_connection(pid, remote, now); }
            }
            if seconds % 30 == 0 { ticking.set_locals(system::local_addresses()); }
            if seconds % 3600 == 0 { ticking.tidy(now); }
            ticking.tick(now);
            seconds += 1;
            std::thread::sleep(Duration::from_secs(1));
        }
    });

    tokio::spawn(pipe::serve(engine, pipe::PIPE.to_string(), server));
    tokio::signal::ctrl_c().await.map_err(|e| e.to_string())
}
