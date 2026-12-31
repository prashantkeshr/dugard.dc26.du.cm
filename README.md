# Dhurta Guard

See which programs use your network, and block them. **Stage 1 shows sample data only**: it does not measure or block anything yet.

In a web browser (then open http://localhost:19300):

```powershell
npm --prefix ui install; npm --prefix ui run dev
```

As a native window (needs Rust and the Microsoft C++ build tools):

```powershell
npm --prefix desktop install; npm --prefix desktop run tauri dev
```

Tests: `npm --prefix ui test`. Design and plan: `docs/superpowers/`.
