import { useState } from 'react'
import type { BlockEvent, Range } from '../bridge/types'
import { useBridge, useQuery } from '../bridge/context'
import RangePicker from '../charts/RangePicker'
import { errorText } from '../lib/errors'
import ErrorNotice from '../shell/ErrorNotice'

const DAYS = ['Sun', 'Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat']

function ActivityGrid({ events }: { events: BlockEvent[] }) {
  const cells = DAYS.map(() => Array<number>(24).fill(0))
  for (const e of events) { const d = new Date(e.at); cells[d.getDay()][d.getHours()]++ }
  const max = Math.max(1, ...cells.flat())
  return (
    <table aria-label="Blocked by day and hour" className="w-full table-fixed border-separate border-spacing-0.5 text-[10px] text-dim">
      <tbody>
        {cells.map((row, d) => (
          <tr key={d}>
            <th className="w-9 text-left font-normal">{DAYS[d]}</th>
            {row.map((n, h) => (
              <td key={h} title={`${DAYS[d]} ${h}:00, ${n} blocked`} className="h-4 rounded-sm" style={{ backgroundColor: n ? `rgb(var(--accent) / ${0.2 + 0.8 * (n / max)})` : 'rgb(var(--raised))' }}>
                <span className="sr-only">{n}</span>
              </td>
            ))}
          </tr>
        ))}
        <tr><th />{Array.from({ length: 24 }, (_, h) => <td key={h}>{h % 6 === 0 ? h : ''}</td>)}</tr>
      </tbody>
    </table>
  )
}

export default function Blocked() {
  const bridge = useBridge()
  const [range, setRange] = useState<Range>('7d')
  const [problem, setProblem] = useState<string | null>(null)
  // switching a list changes Windows' settings, which takes a few seconds
  const [busy, setBusy] = useState<string | null>(null)
  const q = useQuery(() => Promise.all([bridge.blockEvents(range), bridge.blocklists()]), [bridge, range], 5000)
  if (q.error) return <ErrorNotice message={q.error} onRetry={q.reload} />
  if (!q.data) return <p className="text-dim">Loading…</p>
  const [events, lists] = q.data
  const hosts = new Map<string, number>()
  for (const e of events) hosts.set(e.host, (hosts.get(e.host) ?? 0) + 1)
  const top = [...hosts].sort((a, b) => b[1] - a[1]).slice(0, 8)
  if (!bridge.canBlock) return <section className="panel text-sm">Blocking needs the engine to run as administrator. Until then Guard only measures.</section>
  return (
    <>
      <RangePicker value={range} onChange={setRange} />
      {problem && <p role="alert" className="panel border border-bad text-sm">{problem}</p>}
      <section className="panel grid gap-6 lg:grid-cols-[1fr_1.4fr]">
        <div>
          <p data-testid="blocked-count" className="font-display text-4xl font-semibold">{events.length}</p>
          <p className="mb-3 text-sm text-dim">connections blocked</p>
          {top.length === 0 ? <p className="text-sm text-dim">Nothing blocked in this period.</p> : (
            <ul aria-label="Most blocked" className="divide-y divide-line/60 text-sm">
              {top.map(([host, n]) => <li key={host} className="flex justify-between gap-3 py-1.5"><span className="truncate" title={host}>{host}</span><span className="text-dim">{n}</span></li>)}
            </ul>
          )}
        </div>
        <ActivityGrid events={events} />
      </section>
      <section className="panel">
        <h3 className="mb-2 font-semibold">Blocklists</h3>
        <ul className="divide-y divide-line/60">
          {lists.map(l => (
            <li key={l.id} className="flex items-center gap-4 py-3">
              <div className="flex-1">
                <p className="text-sm font-medium">{l.name}</p>
                <p className="text-xs text-dim">{busy === l.id ? 'Applying…' : `${l.domains.toLocaleString()} domains, and everything under them`}</p>
                {l.kind === 'telemetry' && l.enabled && <p className="text-xs text-warn">This can stop some Windows features or updates</p>}
              </div>
              <input type="checkbox" role="switch" aria-label={l.name} checked={l.enabled} disabled={busy !== null} className="h-4 w-4 accent-accent"
                onChange={() => {
                  setProblem(null)
                  setBusy(l.id)
                  bridge.setListEnabled(l.id, !l.enabled).then(q.reload, (e: unknown) => setProblem(errorText(e))).finally(() => setBusy(null))
                }} />
            </li>
          ))}
        </ul>
      </section>
    </>
  )
}
