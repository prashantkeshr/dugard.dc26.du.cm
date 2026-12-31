import { Fragment, useEffect, useState } from 'react'
import { useBridge, useLive, useQuery } from '../bridge/context'
import Customize from '../custom/Customize'
import Terminal from '../custom/Terminal'
import { applyAccent, useLayout } from '../custom/layout'
import FlowBand from '../charts/FlowBand'
import Globe from '../map/Globe'
import WorldMap from '../map/WorldMap'
import { countryName } from '../map/countries'
import { errorText } from '../lib/errors'
import { appHref } from '../lib/links'
import Coverage from '../charts/Coverage'
import ErrorNotice from '../shell/ErrorNotice'
import { formatBytes, formatSpeed } from '../lib/format'

export default function Overview() {
  const bridge = useBridge()
  const live = useLive()
  const last = live.at(-1)
  const [view, setView] = useState<'map' | 'globe'>('map')
  const [layout, setLayout] = useLayout()
  const [editing, setEditing] = useState(false)
  useEffect(() => applyAccent(layout.accent), [layout.accent])
  const q = useQuery(() => Promise.all([bridge.status(), bridge.usage('today'), bridge.apps(), bridge.connections(80), bridge.settings()]), [bridge], 5000)
  const [pausing, setPausing] = useState(false)
  const [problem, setProblem] = useState<string | null>(null)
  if (q.error) return <ErrorNotice message={q.error} onRetry={q.reload} />
  if (!q.data) return <p className="text-dim">Loading…</p>
  const [status, usage, apps, connections, settings] = q.data
  const on = status.protection === 'on'
  const protect = async (next: boolean) => {
    setPausing(true)
    setProblem(null)
    try { await bridge.setProtection(next); q.reload() } catch (e) { setProblem(errorText(e)) } finally { setPausing(false) }
  }
  const top = [...usage.byApp].sort((a, b) => b.down + b.up - a.down - a.up).slice(0, 5)
  const counts = new Map<string, number>()
  for (const c of connections) if (c.country && !c.blocked) counts.set(c.country, (counts.get(c.country) ?? 0) + 1)
  const targets = [...counts].map(([country, count]) => ({ country, count })).sort((a, b) => b.count - a.count)

  const sections = {
    flow: (
      <section className="panel space-y-4">
        <div className="flex flex-wrap items-start justify-between gap-4">
          <div>
            <p className={`text-sm font-semibold ${on && bridge.canBlock ? 'text-good' : 'text-warn'}`}>{!bridge.canBlock ? 'Monitoring only. Nothing is blocked yet' : on ? 'Protection is on' : 'Protection is paused'}</p>
            <p data-testid="today-total" className="font-display text-5xl font-semibold">{formatBytes(usage.total.down + usage.total.up)}</p>
            <p className="text-sm text-dim">used today</p>
            <Coverage usage={usage} />
          </div>
          <dl className="flex gap-6 text-right">
            <div><dt className="text-xs text-dim">Downloading</dt><dd data-testid="live-down" className="text-xl font-semibold text-down">{last ? formatSpeed(last.total.down) : 'Waiting'}</dd></div>
            <div><dt className="text-xs text-dim">Uploading</dt><dd data-testid="live-up" className="text-xl font-semibold text-up">{last ? formatSpeed(last.total.up) : 'Waiting'}</dd></div>
          </dl>
          {bridge.canBlock && <button type="button" className="btn" disabled={pausing} onClick={() => void protect(!on)}>{on ? 'Pause protection' : 'Resume protection'}</button>}
        </div>
        {problem && <p role="alert" className="text-sm text-bad">{problem}</p>}
        {status.vpnOverridesDns && <p className="text-sm text-warn">A VPN is handling DNS, so website blocking may not apply.</p>}
        <FlowBand samples={live} />
      </section>
    ),
    top: (
      <section className="panel">
        <h3 className="mb-2 font-semibold">Busiest programs today</h3>
        {top.length === 0 ? <p className="text-sm text-dim">No data yet</p> : (
          <ul aria-label="Busiest programs today" className="divide-y divide-line/60">
            {top.map(r => (
              <li key={r.appId} className="flex justify-between gap-3 py-2 text-sm">
                <a href={appHref(r.appId)} className="truncate hover:underline">{apps.find(a => a.id === r.appId)?.name ?? r.appId}</a>
                <span className="shrink-0 text-dim">{formatBytes(r.down + r.up)}</span>
              </li>
            ))}
          </ul>
        )}
      </section>
    ),
    map: (
      <section className="panel space-y-3">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <h3 className="font-semibold">Where your programs connect</h3>
          <div className="flex gap-1">
            <button type="button" className="btn" aria-pressed={view === 'map'} onClick={() => setView('map')}>Map</button>
            <button type="button" className="btn" aria-pressed={view === 'globe'} onClick={() => setView('globe')}>Globe</button>
          </div>
        </div>
        {status.source === 'engine' && targets.length === 0 && <p className="text-sm text-dim">Countries are not shown yet: Guard has no country database.</p>}
        {view === 'map' ? <WorldMap home={settings.region} targets={targets} /> : <Globe home={settings.region} targets={targets} motion={layout.motion} />}
        <ul aria-label="Countries your programs reach" className="flex flex-wrap gap-x-4 gap-y-1 text-sm text-dim">
          {targets.map(t => <li key={t.country}>{countryName(t.country)} <span className="text-ink">{t.count}</span></li>)}
        </ul>
      </section>
    ),
  }
  const all = { ...sections, terminal: <Terminal onDone={q.reload} /> }
  return (
    <>
      <button type="button" className="btn" aria-expanded={editing} onClick={() => setEditing(e => !e)}>Customize</button>
      {editing && <Customize layout={layout} onChange={setLayout} />}
      {layout.order.filter(id => !layout.hidden.includes(id)).map(id => <Fragment key={id}>{all[id]}</Fragment>)}
    </>
  )
}
