/** Invented data for the demo. The screens label it "Sample data". */
import type { AppInfo, BlockEvent, Blocklist, Connection, GuardBridge, LiveSample, Range, Settings, Status, Usage } from './types'

export const PROTECTED_REASON = 'Windows needs this to connect'
const MB = 1024 ** 2
const HOUR = 3_600_000
const BUCKETS: Record<Range, number> = { today: 24, '7d': 7, '30d': 30, '90d': 90 }

// id, name, publisher, weight (share of traffic), flags
const APPS: [string, string, string | null, number, ('system' | 'protected')?][] = [
  ['chrome', 'Google Chrome', 'Google LLC', 30], ['dhurta', 'Dhurta Browser', 'Dhurta.inc', 14],
  ['steam', 'Steam', 'Valve Corp.', 18], ['onedrive', 'OneDrive', 'Microsoft Corporation', 10],
  ['teams', 'Microsoft Teams', 'Microsoft Corporation', 8], ['spotify', 'Spotify', 'Spotify AB', 6],
  ['vscode', 'Visual Studio Code', 'Microsoft Corporation', 3], ['discord', 'Discord', 'Discord Inc.', 4],
  ['update', 'Windows Update', 'Microsoft Corporation', 9, 'system'],
  ['telemetry', 'Connected User Experiences', 'Microsoft Corporation', 1, 'system'],
  ['dns-client', 'DNS Client', 'Microsoft Corporation', 1, 'protected'],
  ['long-name', 'background-synchronisation-helper-service-for-an-unnamed-vendor-component-x64-release.exe'.padEnd(90, '_').slice(0, 90), null, 1],
]
const HOSTS: [string | null, string, string][] = [
  ['www.google.com', '142.250.183.4', 'US'], ['github.com', '140.82.112.3', 'US'], ['cdn.steamstatic.com', '23.62.99.10', 'NL'],
  ['api.spotify.com', '35.186.224.24', 'SE'], ['teams.microsoft.com', '52.112.0.14', 'IE'], ['settings-win.data.microsoft.com', '20.42.65.92', 'US'],
  ['gateway.discord.gg', '162.159.130.234', 'US'], ['dhurta.com', '104.21.5.9', 'IN'], ['stats.g.doubleclick.net', '142.250.4.154', 'SG'],
  [null, '13.107.4.52', 'JP'], ['update.code.visualstudio.com', '13.107.246.45', 'IN'], ['app-measurement.com', '172.217.24.78', 'DE'],
]

function mulberry32(seed: number) {
  return () => {
    seed = (seed + 0x6d2b79f5) | 0
    let t = Math.imul(seed ^ (seed >>> 15), 1 | seed)
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296
  }
}

export function createSampleBridge(opts: { seed?: number; now?: () => number; empty?: boolean; fail?: boolean } = {}): GuardBridge {
  const { seed = 1, now = Date.now, empty = false, fail = false } = opts
  const apps: AppInfo[] = APPS.map(([id, name, publisher, , flag]) => ({
    id, name, publisher, path: `C:\\Program Files\\${id}\\${id}.exe`, services: id === 'update' ? ['wuauserv', 'BITS'] : id === 'dns-client' ? ['Dnscache'] : [],
    system: flag !== undefined, protected: flag === 'protected', blocked: false,
  }))
  const lists: Blocklist[] = [
    { id: 'trackers', name: 'Ads and trackers', kind: 'trackers', enabled: true, domains: 84210 },
    { id: 'telemetry-apps', name: 'App telemetry', kind: 'telemetry', enabled: false, domains: 1930 },
    { id: 'telemetry-windows', name: 'Windows telemetry', kind: 'telemetry', enabled: false, domains: 340 },
  ]
  let settings: Settings = { startWithWindows: true, webAccess: true, historyDays: 90, region: 'IN' }
  let protection: Status['protection'] = 'on'
  let cleared = empty

  const guard = <T>(fn: () => T): Promise<T> =>
    fail ? Promise.reject(new Error('Dhurta Guard is not responding')) : new Promise((res, rej) => { try { res(fn()) } catch (e) { rej(e) } })
  const app = (id: string) => {
    const found = apps.find(a => a.id === id)
    if (!found) throw new Error(`Unknown program ${id}`)
    return found
  }

  function usage(range: Range, appId?: string): Usage {
    const n = BUCKETS[range]
    const step = range === 'today' ? HOUR : 24 * HOUR
    const midnight = new Date(now()).setHours(0, 0, 0, 0)
    const start = range === 'today' ? midnight : midnight - (n - 1) * step
    const buckets = Array.from({ length: n }, (_, i) => ({ start: start + i * step, down: 0, up: 0 }))
    const byApp: Usage['byApp'] = []
    if (!cleared) {
      const weights = APPS.reduce((s, a) => s + a[3], 0)
      APPS.forEach(([id, , , weight], a) => {
        if (appId && id !== appId) return
        const rnd = mulberry32(seed * 1000 + a * 31 + n)
        const row = { appId: id, down: 0, up: 0 }
        for (const b of buckets) {
          if (b.start > now()) continue
          const base = (range === 'today' ? 180 : 3200) * MB * (weight / weights)
          const down = Math.round(base * (0.3 + rnd() * 1.4))
          const up = Math.round(down * (0.05 + rnd() * 0.2))
          b.down += down; b.up += up; row.down += down; row.up += up
        }
        byApp.push(row)
      })
    }
    const total = buckets.reduce((t, b) => ({ down: t.down + b.down, up: t.up + b.up }), { down: 0, up: 0 })
    return { range, since: cleared ? now() : start, total, buckets, byApp }
  }

  function connections(limit: number): Connection[] {
    const rnd = mulberry32(seed + 99)
    return Array.from({ length: cleared ? 0 : Math.min(limit, 80) }, (_, i) => {
      const a = apps[Math.floor(rnd() * apps.length)]
      const [host, address, country] = HOSTS[Math.floor(rnd() * HOSTS.length)]
      const tracker = host?.includes('doubleclick') || host?.includes('measurement')
      return {
        id: `c${i}`, appId: a.id, host, address, country, port: 443, protocol: rnd() > 0.85 ? 'udp' as const : 'tcp' as const,
        at: now() - i * 7000, blocked: a.blocked || (protection === 'on' && !!tracker),
      }
    })
  }

  function blockEvents(range: Range): BlockEvent[] {
    if (cleared) return []
    const rnd = mulberry32(seed + 5)
    const hosts = ['stats.g.doubleclick.net', 'app-measurement.com', 'ads.example.net', 'telemetry.example.com']
    const span = range === 'today' ? Math.max(HOUR, now() - new Date(now()).setHours(0, 0, 0, 0)) : BUCKETS[range] * 24 * HOUR
    return Array.from({ length: Math.min(900, BUCKETS[range] * 12) }, () => ({
      at: now() - Math.floor(rnd() * span), appId: apps[Math.floor(rnd() * 8)].id,
      host: hosts[Math.floor(rnd() * rnd() * hosts.length)], reason: 'list' as const, listId: 'trackers',
    })).sort((x, y) => y.at - x.at)
  }

  return {
    canBlock: true,
    status: () => guard(() => ({ source: 'sample', protection, vpnOverridesDns: false })),
    apps: () => guard(() => apps.map(a => ({ ...a }))),
    usage: (range, appId) => guard(() => usage(range, appId)),
    connections: limit => guard(() => connections(limit)),
    blockEvents: range => guard(() => blockEvents(range)),
    blocklists: () => guard(() => lists.map(l => ({ ...l }))),
    settings: () => guard(() => ({ ...settings })),
    setAppBlocked: (id, blocked) => guard(() => {
      const a = app(id)
      if (a.protected && blocked) throw new Error(PROTECTED_REASON)
      a.blocked = blocked
    }),
    setListEnabled: (id, enabled) => guard(() => { const l = lists.find(x => x.id === id); if (l) l.enabled = enabled }),
    setProtection: on => guard(() => { protection = on ? 'on' : 'paused' }),
    updateSettings: patch => guard(() => { settings = { ...settings, ...patch } }),
    clearHistory: () => guard(() => { cleared = true }),
    subscribe(listener) {
      if (fail) return () => {}
      const rnd = mulberry32(seed + 3)
      const timer = setInterval(() => {
        const sample: LiveSample = { at: now(), total: { down: 0, up: 0 }, apps: [] }
        apps.forEach((a, i) => {
          const burst = rnd() * rnd()
          // "Pause protection" lifts all blocking, so paused programs talk again
          const quiet = a.blocked && protection === 'on'
          const down = quiet ? 0 : Math.round(burst * (APPS[i][3] / 8) * MB)
          const up = Math.round(down * 0.12)
          sample.apps.push({ appId: a.id, down, up })
          sample.total.down += down; sample.total.up += up
        })
        listener(sample)
      }, 1000)
      return () => clearInterval(timer)
    },
  }
}
