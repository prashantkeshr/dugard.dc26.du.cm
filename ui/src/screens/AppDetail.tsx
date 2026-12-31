import { useState } from 'react'
import type { Range } from '../bridge/types'
import { useBridge, useQuery } from '../bridge/context'
import { PROTECTED_REASON } from '../bridge/sample'
import RangePicker from '../charts/RangePicker'
import UsageChart from '../charts/UsageChart'
import Coverage from '../charts/Coverage'
import ErrorNotice from '../shell/ErrorNotice'
import { formatBytes } from '../lib/format'
import BlockSwitch from './BlockSwitch'
import ConnectionTable from './ConnectionTable'

export default function AppDetail({ id }: { id: string }) {
  const bridge = useBridge()
  const [range, setRange] = useState<Range>('7d')
  const [problem, setProblem] = useState<string | null>(null)
  const q = useQuery(() => Promise.all([bridge.apps(), bridge.usage(range, id), bridge.connections(80)]), [bridge, id, range], 5000)
  if (q.error) return <ErrorNotice message={q.error} onRetry={q.reload} />
  if (!q.data) return <p className="text-dim">Loading…</p>
  const [apps, usage, connections] = q.data
  const app = apps.find(a => a.id === id)
  const back = <a href="#apps" className="btn inline-block">Back to all programs</a>
  if (!app) return <>{back}<p className="panel text-sm">This program is no longer on the list.</p></>
  const facts: [string, string][] = [['File', app.path], ['Publisher', app.publisher ?? 'Unknown publisher'], ['Services', app.services.join(', ') || 'None']]
  return (
    <>
      {back}
      {problem && <p role="alert" className="panel border border-bad text-sm">{problem}</p>}
      <section className="panel space-y-3">
        <div className="flex items-center justify-between gap-3">
          <h3 className="min-w-0 break-words font-display text-xl font-semibold">{app.name}</h3>
          <BlockSwitch app={app} onError={setProblem} onChanged={q.reload} />
        </div>
        {app.protected && bridge.canBlock && <p className="text-sm text-warn">{app.protectedReason ?? PROTECTED_REASON}</p>}
        <dl className="grid grid-cols-[7rem_1fr] gap-y-1 text-sm">
          {facts.map(([k, v]) => <div key={k} className="contents"><dt className="text-dim">{k}</dt><dd className="break-all">{v}</dd></div>)}
        </dl>
      </section>
      <section className="panel space-y-4">
        <RangePicker value={range} onChange={setRange} />
        <p className="font-display text-2xl font-semibold">{formatBytes(usage.total.down + usage.total.up)}</p>
        <Coverage usage={usage} />
        <UsageChart buckets={usage.buckets} range={range} />
      </section>
      <section className="panel"><ConnectionTable rows={connections.filter(c => c.appId === id).slice(0, 20)} apps={apps} caption="Recent connections" /></section>
    </>
  )
}
