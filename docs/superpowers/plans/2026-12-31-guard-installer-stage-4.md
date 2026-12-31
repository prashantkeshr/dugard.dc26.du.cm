# Dhurta Guard Stage 4: tray, installer, help

**Goal:** Install once; Guard then runs by itself, sits in the tray, and can be removed cleanly.
**Spec:** ../specs/2026-12-31-dhurta-guard-design.md

## Constraints
- No downloads: Tauri's NSIS tools and tray libraries are already cached. Build offline.
- Installed into Program Files; nothing elevated runs from a user-writable folder.
- Uninstall restores DNS and removes the service and start-up task. History stays.

## Tasks
1. `service.rs`: `guard-engine install-service | uninstall-service | service --user <SID>`; restarts after a crash; releases blocks on stop and pre-shutdown.
2. Window: tray icon (speed in tooltip, open, pause, quit), close to tray, one instance, start with Windows (`--tray`).
3. Installer: NSIS, per machine, hooks call the service commands.
4. Help screen.
5. One fresh reviewer; then install and uninstall on the PC only with the user's yes.

## Rulings
- The service serves the account that installed it (its SID). Other accounts are not supported yet.
- "Start with Windows" means the tray icon; the service always starts with Windows.
