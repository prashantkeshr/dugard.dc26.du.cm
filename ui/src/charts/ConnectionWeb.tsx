import type { AppInfo, Connection } from '../bridge/types'

const MAX_HOSTS = 40, ROW = 18

/** Programs on the left, the places they talk to on the right. */
export default function ConnectionWeb({ rows, apps }: { rows: Connection[]; apps: AppInfo[] }) {
  const allHosts = [...new Set(rows.map(r => r.host ?? r.address))]
  const hosts = allHosts.slice(0, MAX_HOSTS)
  const appIds = [...new Set(rows.map(r => r.appId))]
  const height = Math.max(hosts.length, appIds.length, 1) * ROW + ROW
  const hostY = (h: string) => hosts.indexOf(h) * ROW + ROW
  const appY = (id: string) => ((appIds.indexOf(id) + 0.5) / appIds.length) * height
  return (
    <div>
      <svg role="group" aria-label="Which programs connect where" viewBox={`0 0 700 ${height}`} className="w-full">
        {rows.filter(r => hosts.includes(r.host ?? r.address)).map(r => (
          <path key={r.id} d={`M190,${appY(r.appId)} C300,${appY(r.appId)} 300,${hostY(r.host ?? r.address)} 420,${hostY(r.host ?? r.address)}`}
            className={`fill-none ${r.blocked ? 'stroke-bad' : 'stroke-accent'}`} strokeOpacity="0.35" strokeDasharray={r.blocked ? '4 3' : undefined} />
        ))}
        {appIds.map(id => (
          <g key={id} data-testid="app-node">
            <title>{apps.find(a => a.id === id)?.name ?? id}</title>
            <circle cx="190" cy={appY(id)} r="4" className="fill-accent" />
            <text x="180" y={appY(id) + 4} textAnchor="end" className="fill-ink text-[11px]">{(apps.find(a => a.id === id)?.name ?? id).replace(/^(.{27}).+/, '$1…')}</text>
          </g>
        ))}
        {hosts.map(h => (
          <g key={h} data-testid="host-node">
            <circle cx="420" cy={hostY(h)} r="3" className="fill-dim" />
            <text x="430" y={hostY(h) + 4} className="fill-dim text-[11px]">{h}</text>
          </g>
        ))}
      </svg>
      {allHosts.length > MAX_HOSTS && <p className="text-sm text-dim">+{allHosts.length - MAX_HOSTS} more</p>}
      {rows.some(r => r.blocked) && <p className="text-xs text-dim">Dashed red lines were blocked.</p>}
    </div>
  )
}
