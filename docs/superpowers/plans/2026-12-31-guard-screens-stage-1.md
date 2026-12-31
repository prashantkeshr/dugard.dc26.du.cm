# Dhurta Guard Stage 1: Screens with Sample Data

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** All Dhurta Guard screens working on sample data, both in a web browser and in a native Tauri window.

**Architecture:** One React app in `ui/` talks only to a `GuardBridge` interface. This stage supplies `SampleBridge`; Stage 2 adds the engine. `desktop/` is a Tauri 2 shell that loads the same app.

**Tech Stack:** React 19, TypeScript (strict), Tailwind 3, Vite 8, Vitest 5 + Testing Library + jsdom, `d3-geo` + `topojson-client` + `world-atlas`, Tauri 2.

**Spec:** `docs/superpowers/specs/2026-12-31-dhurta-guard-design.md`

**Later plans (not here):** Stage 2 read-only engine and web access, Stage 3 blocking, Stage 4 tray, installer, help.

## Global Constraints

- All paths are relative to `S:\Projects\Claude project\Dhurta-space\dhurta-guard`.
- No Electron. No files copied from DhurtaBlack; it is a reference for ideas only and is not modified.
- Sample mode shows the text `Sample data` on every screen.
- Never show made-up numbers as real: if the bridge fails, show an error, not old or invented figures.
- No network requests at runtime: no web fonts, CDN links, map tiles or IP lookups.
- Ranges are exactly Today / 7 / 30 / 90 days.
- Dark and light themes.
- Plain wording a non-technical person understands.
- Use the `frontend-design` skill before building screens and the `dataviz` skill before any chart.

## Review Focus

1. Fresh install with no history: charts and totals show an empty state, never `NaN` or a broken axis (Task 5).
2. The bridge throws or the engine disappears: visible error, block switch returns to its old position (Tasks 4, 6).
3. A program with no publisher or a very long name: falls back cleanly and does not break the layout (Task 6).
4. Protected Windows component: its block switch is disabled with a reason (Task 6).
5. Corrupt saved layout or theme in browser storage: defaults load (Task 10).

## File Structure

```
ui/src/
  bridge/   types.ts, sample.ts, context.tsx
  lib/      format.ts, storage.ts
  shell/    App.tsx, Nav.tsx, ErrorNotice.tsx, theme.ts
  charts/   UsageChart.tsx, UsageTable.tsx, Sparkline.tsx
  map/      WorldMap.tsx, Globe.tsx, countries.ts
  screens/  Overview.tsx, Usage.tsx, Apps.tsx, AppDetail.tsx, Connections.tsx, Blocked.tsx, Settings.tsx
  custom/   layout.ts, Customize.tsx, Terminal.tsx, commands.ts
ui/tests/   one test file per task
desktop/src-tauri/
```

Commands below run in `ui/` unless stated. Every test run: `npx vitest run tests/<file>`; expect FAIL before implementing and PASS after.

---

### Task 1: Project scaffold

**Files:** Create `.gitignore`, `ui/package.json`, `ui/vite.config.ts`, `ui/tsconfig.json`, `ui/tailwind.config.ts`, `ui/postcss.config.js`, `ui/index.html`, `ui/src/main.tsx`, `ui/src/index.css`, `ui/src/shell/App.tsx`; test `ui/tests/app.test.tsx`.

**Produces:** `App(): JSX.Element`; scripts `dev` (port 19300, strict), `build`, `test`, `typecheck`.

- [ ] Run `git init` in `dhurta-guard/`; ignore `node_modules`, `dist`, `target`.
- [ ] Set up Vite, React, TypeScript, Tailwind 3, Vitest (jsdom). Define theme colours as CSS variables with `:root` (dark) and `[data-theme="light"]`; use a new palette, not DhurtaBlack's.
- [ ] Test `shows the product name`: `render(<App />)` then `expect(screen.getByRole('heading', { name: 'Dhurta Guard' })).toBeInTheDocument()`.
- [ ] Implement, then run `npm test && npm run typecheck && npm run build`; all succeed.
- [ ] Commit `chore: scaffold Dhurta Guard screens`.

### Task 2: Bridge types and formatting

**Files:** Create `ui/src/bridge/types.ts`, `ui/src/lib/format.ts`; test `ui/tests/format.test.ts`.

**Produces:**

```ts
export type AppId = string
export type Range = 'today' | '7d' | '30d' | '90d'
export interface Bytes { down: number; up: number }        // bytes, or bytes/s for speeds
export interface AppInfo { id: AppId; name: string; path: string; publisher: string | null; services: string[]; system: boolean; protected: boolean; blocked: boolean }
export interface LiveSample { at: number; total: Bytes; apps: (Bytes & { appId: AppId })[] }
export interface Usage { range: Range; since: number; total: Bytes; buckets: (Bytes & { start: number })[]; byApp: (Bytes & { appId: AppId })[] }
export interface Connection { id: string; appId: AppId; host: string | null; address: string; port: number; protocol: 'tcp' | 'udp'; country: string | null; at: number; blocked: boolean }
export interface BlockEvent { at: number; appId: AppId | null; host: string; reason: 'app' | 'list'; listId: string | null }
export interface Blocklist { id: string; name: string; kind: 'trackers' | 'telemetry'; enabled: boolean; domains: number }
export interface Settings { startWithWindows: boolean; webAccess: boolean; historyDays: number; region: string }  // ISO 3166-1 alpha-2
export interface Status { source: 'sample' | 'engine'; protection: 'on' | 'paused'; vpnOverridesDns: boolean }
export interface GuardBridge {
  status(): Promise<Status>
  apps(): Promise<AppInfo[]>
  usage(range: Range, appId?: AppId): Promise<Usage>
  connections(limit: number): Promise<Connection[]>
  blockEvents(range: Range): Promise<BlockEvent[]>
  blocklists(): Promise<Blocklist[]>
  settings(): Promise<Settings>
  setAppBlocked(id: AppId, blocked: boolean): Promise<void>
  setListEnabled(id: string, enabled: boolean): Promise<void>
  setProtection(on: boolean): Promise<void>
  updateSettings(patch: Partial<Settings>): Promise<void>
  clearHistory(): Promise<void>
  subscribe(listener: (sample: LiveSample) => void): () => void
}
// format.ts
export function formatBytes(n: number): string
export function formatSpeed(bytesPerSecond: number): string
```

- [ ] Tests: `formatBytes(0)` is `'0 B'`; `1023` is `'1023 B'`; `1024` is `'1.0 KB'`; `1024*1024-1` is `'1.0 MB'`; `3.1*1024**3` is `'3.1 GB'`; `NaN` and `-1` are `'0 B'`; `formatSpeed(2.4*1024**2)` is `'2.4 MB/s'`.
- [ ] Implement, pass, commit `feat: bridge contract and formatting`.

### Task 3: Sample bridge

**Files:** Create `ui/src/bridge/sample.ts`; test `ui/tests/sample.test.ts`.

**Consumes:** Task 2 types.
**Produces:** `createSampleBridge(opts?: { seed?: number; now?: () => number; empty?: boolean; fail?: boolean }): GuardBridge`. `empty` gives no history; `fail` makes every promise reject. Includes about 12 programs, one of them `protected: true` (id `dns-client`), one with `publisher: null` and a 90-character name (id `long-name`), and `chrome`.

- [ ] Tests: same seed and `now` give equal `usage('7d')`; `total.down` equals the sum of `byApp[].down` and of `buckets[].down`; bucket counts are 24, 7, 30, 90 for the four ranges; `empty` gives `total {down:0, up:0}` and `byApp []`; `setAppBlocked('chrome', true)` is reflected in `apps()` and chrome's next live speed is 0; `setAppBlocked('dns-client', true)` rejects; `subscribe` fires once per second (fake timers) and stops after unsubscribe.
- [ ] Implement with a small seeded generator; pass; commit `feat: sample data bridge`.

### Task 4: App shell

**Files:** Create `bridge/context.tsx`, `shell/Nav.tsx`, `shell/ErrorNotice.tsx`, `shell/theme.ts`, `lib/storage.ts`; modify `App.tsx`; test `tests/shell.test.tsx`.

**Produces:** `BridgeProvider({bridge, children})`, `useBridge(): GuardBridge`, `useQuery<T>(load: () => Promise<T>, deps: unknown[]): { data: T | null; error: string | null; reload(): void }`, `useLive(): LiveSample[]` (last 60), `App({ bridge?: GuardBridge })`, `readStored<T>(key: string, parse: (raw: unknown) => T | null, fallback: T): T`, `writeStored(key: string, value: unknown): void`.

- [ ] Tests: navigation has Overview, Data usage, Apps, Connections, Blocked, Settings, and each shows its heading and the text `Sample data`; with `createSampleBridge({fail:true})` an element with role `alert` appears and no byte figure is on screen; theme button flips `data-theme` and it persists across a re-mount.
- [ ] Implement (`useQuery` clears `data` on error); pass; commit `feat: app shell`.

### Task 5: Data usage screen

**Files:** Create `charts/UsageChart.tsx`, `charts/UsageTable.tsx`, `screens/Usage.tsx`; test `tests/usage.test.tsx`.

**Produces:** `UsageChart({ buckets, range })`, `UsageTable({ rows }: { rows: (Bytes & { label: string; href?: string })[] })`, `niceMax(bytes: number): number`.

- [ ] Tests: `niceMax(0)` is `1048576` and `niceMax(3*1024**2)` is `5*1024**2`; four range buttons, pressed state follows the choice; a Graph/Table switch shows the same totals; the program list is sorted by down+up, largest first; with `empty:true` the screen says `No data yet` and the text `NaN` is absent.
- [ ] Implement as hand-built SVG: stacked download and upload bars, legend, value on hover and keyboard focus, then a ranked list by program. Pass; commit `feat: data usage screen`.

### Task 6: Apps list and detail

**Files:** Create `screens/Apps.tsx`, `screens/AppDetail.tsx`, `charts/Sparkline.tsx`; test `tests/apps.test.tsx`.

**Consumes:** `UsageChart`, `useLive`. **Produces:** `Sparkline({ values }: { values: number[] })`.

- [ ] Tests: rows show name, live speed, today's total and a switch; search `chr` leaves Chrome; toggling calls `setAppBlocked('chrome', true)`; when that call rejects, the switch returns to off and an alert shows; `dns-client` switch is disabled with the text `Windows needs this to connect`; `long-name` row has the full name in `title` and shows `Unknown publisher`; choosing a row opens detail with path, publisher, services, a usage chart and its connections.
- [ ] Implement; pass; commit `feat: apps screens`.

### Task 7: Overview with map and globe

**Files:** Create `map/countries.ts`, `map/WorldMap.tsx`, `map/Globe.tsx`, `screens/Overview.tsx`; test `tests/overview.test.tsx`.

**Produces:** `countryPoint(code: string): [lon: number, lat: number] | null`; `WorldMap({ home, targets })`, `Globe({ home, targets })` with `home: string`, `targets: { country: string; count: number }[]`.

- [ ] Tests: `countryPoint('IN')` returns a point inside India's bounds, `countryPoint('ZZ')` is null; Overview shows protection state, today's total, live down and up, top five programs; `Pause protection` calls `setProtection(false)` and the label changes to `Resume protection`; map has a text list of countries with counts.
- [ ] Draw with `d3-geo` from the bundled `world-atlas` file; globe rotates by drag and stays still under `prefers-reduced-motion`. Pass; commit `feat: overview`.

### Task 8: Connections

**Files:** Create `screens/Connections.tsx`, `charts/ConnectionWeb.tsx`; test `tests/connections.test.tsx`.

- [ ] Tests: feed shows program, host (or address when host is null), country, allowed or blocked; filter by program narrows it; connection web renders one node per program and per host, at most 40 hosts, with the rest counted as `+N more`; a Pause button freezes the feed.
- [ ] Implement; pass; commit `feat: connections screen`.

### Task 9: Blocked and Settings

**Files:** Create `screens/Blocked.tsx`, `screens/Settings.tsx`; test `tests/blocked-settings.test.tsx`.

- [ ] Tests: blocked count and top hosts follow the chosen range; a day-by-hour activity grid renders; list switch calls `setListEnabled`; turning on a `telemetry` list shows the warning `This can stop some Windows features or updates`; settings save through `updateSettings`; Clear history asks for confirmation first and only then calls `clearHistory`.
- [ ] Implement, including a short "What Guard keeps on this PC" summary and the spec's three known limits. Pass; commit `feat: blocked and settings screens`.

### Task 10: Customize and terminal

**Files:** Create `custom/layout.ts`, `custom/Customize.tsx`, `custom/commands.ts`, `custom/Terminal.tsx`; modify `Overview.tsx`; test `tests/custom.test.tsx`.

**Produces:** `parseLayout(raw: unknown): { order: string[]; hidden: string[]; accent: string; motion: boolean }`; `runCommand(line: string, bridge: GuardBridge): Promise<string>` with `help`, `usage [range]`, `top`, `block <name>`, `allow <name>`, `pause`, `resume`, `clear`.

- [ ] Tests: `parseLayout('junk')`, `parseLayout(null)` and unknown section ids give a full default order; hiding and reordering persists; `usage 7d` returns a total; `block chrome` blocks; `block nothing` returns `No program called "nothing"`; `block dns-client` returns the protected reason.
- [ ] Implement; pass; commit `feat: customize and terminal`.

### Task 11: Native window

**Files:** Create `desktop/package.json`, `desktop/src-tauri/` (`Cargo.toml`, `tauri.conf.json`, `capabilities/default.json`, `build.rs`, `src/main.rs`, icons), `README.md`.

- [ ] Set up Tauri 2 (`productName` `Dhurta Guard`, identifier `inc.dhurta.guard`, window 1100x720, min 800x560); `devUrl` `http://localhost:19300`, `frontendDist` `../../ui/dist`; content security policy allows only bundled content; no extra permissions.
- [ ] In `desktop/`, run `npm run tauri dev`: the window opens, all six screens load, `Sample data` is visible.
- [ ] Run `npm run tauri build`: it finishes and produces an installer under `src-tauri/target/release/bundle`.
- [ ] In `ui/`, run `npm test && npm run typecheck && npm run build`, then open `npm run dev` in a browser and check each screen in dark and light, at 800px and 1440px wide.
- [ ] Write `README.md` with both run commands; commit `feat: native window`.
