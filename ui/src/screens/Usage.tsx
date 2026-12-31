import { useState } from 'react'
import type { Range } from '../bridge/types'
import { useBridge, useQuery } from '../bridge/context'
import RangePicker from '../charts/RangePicker'
import UsageChart, { bucketLabel } from '../charts/UsageChart'
import UsageTable from '../charts/UsageTable'
import Coverage, { unmeasured } from '../charts/Coverage'
import ErrorNotice from '../shell/ErrorNotice'
import { formatBytes } from '../lib/format'
import { appHref } from '../lib/links'

export default function Usage() {
  const bridge = useBridge()
  const [range, setRange] = useState<Range>('7d')
  const [table, setTable] = useState(false)
  const q = useQuery(() => Promise.all([bridge.usage(range), bridge.apps()]), [bridge, range], 5000)
  if (q.error) return <ErrorNotice message={q.error} onRetry={q.reload} />
  const [usage, apps] = q.data ?? [null, []]
  const rows = [...(usage?.byApp ?? [])].sort((a, b) => b.down + b.up - a.down - a.up).map(r => ({
    ...r, key: r.appId, label: apps.find(a => a.id === r.appId)?.name ?? r.appId, href: appHref(r.appId),
  }))
  const empty = usage !== null && usage.total.down + usage.total.up === 0
  return (
    <>
      <RangePicker value={range} onChange={setRange} />
      {!usage ? <p className="text-dim">Loading…</p> : empty ? (
        <section className="panel"><p className="font-semibold">No data yet</p><p className="text-sm text-dim">Usage appears here as your programs use the network.</p><Coverage usage={usage} /></section>
      ) : (
        <>
          <section className="panel space-y-4">
            <div className="flex flex-wrap items-end justify-between gap-3">
              <div>
                <p data-testid="total" className="font-display text-4xl font-semibold">{formatBytes(usage.total.down + usage.total.up)}</p>
                <p className="mt-1 text-sm text-dim">{formatBytes(usage.total.down)} down, {formatBytes(usage.total.up)} up</p>
                <Coverage usage={usage} />
              </div>
              <div className="flex gap-1">
                <button type="button" className="btn" aria-pressed={!table} onClick={() => setTable(false)}>Graph</button>
                <button type="button" className="btn" aria-pressed={table} onClick={() => setTable(true)}>Table</button>
              </div>
            </div>
            {table ? (
              <div className="max-h-80 overflow-y-auto">
                <UsageTable caption="Usage over time" heading={range === 'today' ? 'Hour' : 'Day'} rows={usage.buckets.map(b => ({ key: String(b.start), label: bucketLabel(b.start, range), down: b.down, up: b.up, note: unmeasured(b) ? 'Not measured' : undefined }))} />
              </div>
            ) : <UsageChart buckets={usage.buckets} range={range} />}
          </section>
          <section className="panel"><UsageTable caption="Usage by program" heading="Program" rows={rows} /></section>
        </>
      )}
    </>
  )
}
