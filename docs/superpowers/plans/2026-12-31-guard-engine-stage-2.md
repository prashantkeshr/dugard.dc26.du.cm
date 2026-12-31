# Dhurta Guard Stage 2: Read-only Engine

**Goal:** Real traffic, connections and history from this PC, shown in the native window and in a web browser.

**Spec:** `../specs/2026-12-31-dhurta-guard-design.md`. Method: built inline, test first, one fresh reviewer at the end.

## Constraints

- Read-only: no firewall filters, no DNS changes, nothing blocked. Screens must say so and never claim protection.
- The engine never invents data. What it cannot measure is shown as an error or "Unknown".
- The native window and an engine-served page never fall back to sample data.
- Web access: 127.0.0.1 only; one-time link gives a session cookie; wrong `Host`, foreign or missing `Origin` on API calls, or no session are refused; can be switched off in Settings.
- Pipe: signed-in user, Administrators and SYSTEM only; remote clients rejected.
- No outbound network requests. No file downloads without the user's approval (so no country database yet).
- Loopback traffic is not counted.

## Decisions

- The engine runs as an elevated console program in this stage. Registering it as a Windows service goes with the installer (Stage 4).
- "Publisher" is the company name in the file's version information, not a verified signature.
- One method dispatcher serves both transports; live speeds are polled once a second.

## Files (`engine/src/`)

| File | Responsibility |
|---|---|
| `model.rs` | JSON types matching `ui/src/bridge/types.ts` |
| `store.rs` | SQLite: per-minute rows, roll-up to hours, queries by range, settings, clear |
| `monitor.rs` | In-memory state: per-program counters, recent connections, DNS names |
| `etw.rs` | Kernel-Network and DNS-Client events into the monitor |
| `procs.rs` | PID to program: path, name, company, services |
| `api.rs` | `dispatch(method, params)` |
| `web.rs` | Loopback HTTP server, one-time link, session and origin checks |
| `pipe.rs` | Named pipe server |
| `main.rs` | Wiring, one-second tick |

## Tasks

1. **History store.** Tests: minute rows sum into `today` (24 hourly) and `7d`/`30d`/`90d` (daily, local midnight); totals equal bucket and program sums; roll-up keeps totals; pruning honours `historyDays`; clear empties; empty store gives zeros.
2. **Monitor and API.** Tests: events add to per-program totals; loopback ignored; DNS answers name later connections; `live` gives bytes per second; write methods for blocking return "Blocking arrives in the next stage"; `status` has `canBlock:false`, `protection:"off"`.
3. **Web and pipe.** Tests: request without session 401; bad Host 403; missing or foreign Origin 403; one-time token works once; web access off 403; pipe round-trip of one request.
4. **Capture.** ETW session and process lookup. Verified on this PC with a download of known size (needs administrator).
5. **Screens.** `engine.ts` bridge (pipe in Tauri, HTTP when the page is served by the engine); `Status.canBlock`; block switches and lists unavailable with a reason; "Monitoring only" instead of "Protection is on".
6. **Verify and review.** All tests; both front ends against a running engine; fresh reviewer.
