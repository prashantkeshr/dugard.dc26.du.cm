# Dhurta Guard Stage 3: blocking

**Goal:** Block a program, and block tracker and telemetry domains, without ever leaving the PC without internet.
**Spec:** ../specs/2026-12-31-dhurta-guard-design.md

## Constraints
- Elevated engine only; otherwise `canBlock` is false and nothing is claimed.
- Program blocks are Windows Filtering Platform filters in a dynamic session: Windows removes them when the engine exits.
- DNS is changed only while at least one list is on and protection is not paused. All lists start off.
- No downloads: the lists are short built-in ones. No new crates.

## Safety for DNS
1. Change nothing until the resolver is listening on 127.0.0.1:53 and [::1]:53 and an upstream server has answered.
2. Save the old servers to disk first.
3. Restore on: list off, pause, Ctrl+C, console close, next engine start, and by a helper process if the engine dies.
4. While redirected, a start-up task (inline PowerShell, no file of ours) restores DNS after a power cut.
5. `guard-engine --restore-dns` restores by hand.

## Tasks
1. Program blocking: `shield.rs` (what to apply), `wfp.rs` (filters, blocked-connection events), store of blocked programs and events. Protected: the engine, Windows core networking, svchost services (not blockable yet), kernel, unknown, Defender.
2. Domain blocking: `lists.rs`, `dns.rs` (resolver), `redirect.rs` (change and restore DNS, watchdog, start-up task, VPN notice).
3. Screens: `canBlock` from the engine's status; reasons for programs that cannot be blocked; honest limits.
4. Verify: unit tests; elevated test with a copy of curl; system DNS switch only with the user's approval; one fresh reviewer.

## Rulings
- Blocked domains answer "no such name". Which program asked is not recorded (Windows asks on its behalf).
- Blocks apply only while the engine runs, until the service arrives in step 4.
