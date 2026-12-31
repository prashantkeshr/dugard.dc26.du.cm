# Dhurta Guard

See which programs use your network. Run as administrator, it can block programs and tracker or telemetry domains, while it is running.

**Download:** the Windows installer is on the [Releases page](https://github.com/prashantkeshr/dugard.dc26.du.cm/releases). It needs an administrator account and has only been tried on Windows 11.

Build the installer (needs Node, Rust and the Microsoft C++ build tools):

```powershell
npm --prefix ui install; npm --prefix desktop install; npm --prefix desktop run tauri build
```

It is written to `desktop\src-tauri\target\release\bundle\nsis\`. Running it installs Dhurta Guard into Program Files and starts its engine as a Windows service; uninstalling it from Windows Settings removes the service, puts DNS back and keeps the history unless you tick the box to delete application data. It always installs into Program Files. The installer is not signed, so Windows may warn before running it. If the PC lacks Microsoft's WebView2, the installer downloads it.

To run without installing, start the engine as administrator (its console shows a one-time browser link), then the window:

```powershell
Start-Process engine\target\release\guard-engine.exe -Verb RunAs
```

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
