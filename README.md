# Dhurta Guard

See which programs use your network. **It only measures for now: nothing is blocked yet.**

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

History is kept in `C:\ProgramData\Dhurta Guard`. Screens alone, on sample data: `npm --prefix ui run dev`.
Tests: `npm --prefix ui test` and `cargo test --manifest-path engine/Cargo.toml`. Design and plans: `docs/superpowers/`.
