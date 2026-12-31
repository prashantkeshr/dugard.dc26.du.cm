# Dhurta Guard

See which programs use your network. Run as administrator, it can block programs and tracker or telemetry domains, while it is running.

Build once (needs Node, Rust and the Microsoft C++ build tools):

```powershell
npm --prefix ui install; npm --prefix ui run build; cargo build --release --manifest-path engine/Cargo.toml; npm --prefix desktop install; npm --prefix desktop run tauri build -- --no-bundle
```

Start the engine (Windows asks for administrator rights; its console shows a one-time browser link):

```powershell
Start-Process engine\target\release\guard-engine.exe -Verb RunAs
```

Open the window:

```powershell
desktop\src-tauri\target\release\dhurta-guard.exe
```

History is kept in `C:\ProgramData\Dhurta Guard`. Domain blocking changes Windows' DNS servers while a list is on, and puts them back when it goes off or the engine ends. If DNS is ever left broken, run this as administrator:

```powershell
engine\target\release\guard-engine.exe --restore-dns
```

Or set it back by hand: `Get-NetAdapter | Set-DnsClientServerAddress -ResetServerAddresses`.

Screens alone, on sample data: `npm --prefix ui run dev`.
Tests: `npm --prefix ui test` and `cargo test --manifest-path engine/Cargo.toml`. Design and plans: `docs/superpowers/`.
