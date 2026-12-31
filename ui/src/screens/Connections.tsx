import { useState } from 'react'
import { useBridge, useQuery } from '../bridge/context'
import ConnectionWeb from '../charts/ConnectionWeb'
import ErrorNotice from '../shell/ErrorNotice'
import ConnectionTable from './ConnectionTable'

export default function Connections() {
  const bridge = useBridge()
  const [paused, setPaused] = useState(false)
  const [program, setProgram] = useState('')
  const q = useQuery(() => Promise.all([bridge.connections(80), bridge.apps()]), [bridge], paused ? undefined : 2000)
  if (q.error) return <ErrorNotice message={q.error} onRetry={q.reload} />
  if (!q.data) return <p className="text-dim">Loading…</p>
  const [all, apps] = q.data
  const rows = program ? all.filter(c => c.appId === program) : all
  return (
    <>
      <div className="flex flex-wrap items-center gap-3">
        <label className="flex min-w-0 max-w-full items-center gap-2 text-sm text-dim">Program
          <select className="field min-w-0 max-w-xs text-ink" value={program} onChange={e => setProgram(e.target.value)}>
            <option value="">All programs</option>
            {apps.map(a => <option key={a.id} value={a.id}>{a.name}</option>)}
          </select>
        </label>
        <button type="button" className="btn" aria-pressed={paused} onClick={() => setPaused(p => !p)}>{paused ? 'Resume' : 'Pause'}</button>
      </div>
      <section className="panel"><ConnectionWeb rows={rows} apps={apps} /></section>
      <section className="panel"><ConnectionTable rows={rows} apps={apps} caption="Live connections" /></section>
    </>
  )
}
