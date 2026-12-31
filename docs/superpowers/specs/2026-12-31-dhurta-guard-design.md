# Dhurta Guard: design

Date: 31 December 2026. Status: waiting for approval.

## Intent

A lightweight Windows app that shows which programs use the network, how much and where they connect, and lets the user block them. It reads like Android's data usage screen, with graphs and lists. It should also show that Dhurta can do systems and networking engineering beyond web apps.

## Goals

- Live upload and download speed for each program.
- History by day, week and month, per program, as graphs and as tables.
- Where each program connects (domain, address, country).
- Block a program, or block trackers and telemetry system-wide.
- Friendly enough for someone who doesn't know what an IP address is.
- Take ideas from DhurtaBlack's OMNI dashboard so Guard feels like Dhurta, with its own design and code.
- Work both as a native window and in a web browser.

**Not in version 1:** ask-before-connecting popups, Android, data limits and warnings, profiles, weekly reports, accounts or cloud sync.

**It has failed if:** it breaks the user's internet, sends their data anywhere, or shows made-up numbers as real ones.

## Constraints

- Windows 10 and 11. No Electron. No custom kernel driver.
- The engine needs administrator rights (installed once). The window does not.
- Everything stays on the machine. The only outbound requests are blocklist downloads and update checks, both can be turned off.
- History starts on the day of install.

## Approaches considered

| Option | Trade-off | Result |
|---|---|---|
| Rust engine + Tauri window | Web view uses more memory while open than a native window | **Chosen**, together with the next one |
| Rust engine + dashboard in the browser | A local web port that can control the firewall needs securing | **Chosen**, as a second way to open the same screens |
| Fully native Rust (Slint) | No web-first stage, cannot share screens with the web | Rejected |

## Parts

### Engine (`guard-service`, Rust, Windows service)

| Job | How |
|---|---|
| Bytes per program | ETW `Microsoft-Windows-Kernel-Network` events, grouped by process |
| Live connections | Windows TCP and UDP tables |
| Domain per program | ETW `Microsoft-Windows-DNS-Client` events |
| Program identity | Path, name, icon, publisher; service names for `svchost` |
| Block a program | Windows Filtering Platform filters, no driver |
| Block domains | Local DNS resolver on 127.0.0.1 using blocklists |
| Country | Offline IP database shipped with the app |
| History | SQLite: per minute, rolled up to hour and day |

Traffic inside the machine (loopback) is not counted. The resolver covers IPv4 and IPv6 and forwards allowed lookups to the DNS server the machine used before. The map's "you are here" point comes from the Windows region setting, which the user can change, so no public-IP lookup is needed.

### Screens (React 19, TypeScript, Tailwind 3, Vite)

One set of screens, written once, running in two places. They only call a `GuardBridge` interface:

| Where | How it gets data |
|---|---|
| Native window (Tauri 2) | Named pipe to the engine, limited to the signed-in local user |
| Web browser on this PC | Local web address served by the engine |
| Web browser without the engine | Sample data, labelled "Sample data" on every screen (a demo) |

**Securing the web access:** it listens on 127.0.0.1 only, so other devices cannot reach it. It is opened from the tray or window with a one-time link that starts a session. The engine rejects requests with a foreign `Origin` or `Host` header, so other websites cannot control the firewall. It can be switched off in Settings.

| Screen | Contents | Idea taken from DhurtaBlack |
|---|---|---|
| Overview | Protection status, totals, live speed, world map and globe | OMNI's shield dial, live figures, map |
| Data usage | Today / 7 / 30 / 90 days, graph or table, by program | Data usage card |
| Apps | List with icon, speed, total, block switch; detail page per program | List pages |
| Connections | Live feed and connection web | Connection web |
| Blocked | What was blocked and when; blocklist switches | Blocked report, activity map |
| Settings | Start with Windows, web access, lists, history length, clear data | "Kept here" summary |
| Customize and terminal | Reorder sections, colour, motion; text commands | OMNI customize and terminal |

These are new components with their own layout, designed for watching programs instead of websites. DhurtaBlack is a reference only: no files are copied and it is not changed. Dark and light themes are included. A tray icon shows current speed and opens the window.

## Safety rules

- Before changing the system DNS, save the old setting. Restore it when the engine stops, is uninstalled, or cannot start its resolver. The service restarts itself after a crash.
- A "Pause protection" button in the window and tray removes all blocking at once.
- Uninstall removes every filter the app added.
- Never block Windows core networking (DHCP, DNS client). Warn before blocking other Windows components.

## Known limits (shown in the app's help)

- Apps using their own encrypted DNS, including some browsers, can get past domain blocking. Blocking the whole app still works.
- A VPN can override the DNS setting. Guard shows when this happens.
- One domain lookup can be shared between programs, so domain attribution is best effort.

## Build order

1. Screens with sample data, running in the browser.
2. Engine, read-only: traffic, connections, history, shown in the native window and the web browser.
3. Blocking: programs, then domains.
4. Tray, installer, help.

Each stage is usable and checked before the next.

## Testing

- Unit tests for rollups, blocklist matching and bridge messages.
- Confirm the web address refuses other devices, foreign origins and requests without a session.
- Compare measured totals with a download of known size.
- On a real machine: block an app and confirm it loses the network; kill the engine and confirm internet still works; uninstall and confirm DNS and filters are restored.

## Left to the builder

- Choice of crates and the exact pipe message format.
- Which blocklists and IP database, after checking each licence.
- Memory target: engine under 50 MB when idle. This is a goal to measure, not a promise.
