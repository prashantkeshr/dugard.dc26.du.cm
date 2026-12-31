import { useEffect, useState } from 'react'
import { useBridge, useLive, useQuery } from '../bridge/context'
import { PROTECTED_REASON } from '../bridge/sample'
import Sparkline from '../charts/Sparkline'
import AppIcon from '../charts/AppIcon'
import ErrorNotice from '../shell/ErrorNotice'
import { formatBytes, formatSpeed } from '../lib/format'
import AppDetail from './AppDetail'
import BlockSwitch from './BlockSwitch'
import { appHref, appIdFromHash } from '../lib/links'

const idFromHash = () => appIdFromHash(location.hash)

export default function Apps() {
  const [selected, setSelected] = useState<string | null>(idFromHash)
  useEffect(() => {
    const sync = () => setSelected(idFromHash())
    addEventListener('hashchange', sync)
    return () => removeEventListener('hashchange', sync)
  }, [])
  return selected ? <AppDetail id={selected} /> : <AppList />
}

function AppList() {
  const bridge = useBridge()
  const live = useLive()
  const [search, setSearch] = useState('')
  const [problem, setProblem] = useState<string | null>(null)
  const q = useQuery(() => Promise.all([bridge.apps(), bridge.usage('today')]), [bridge], 5000)
  if (q.error) return <ErrorNotice message={q.error} onRetry={q.reload} />
  if (!q.data) return <p className="text-dim">Loading…</p>
  const [apps, usage] = q.data
  const total = (id: string) => { const r = usage.byApp.find(x => x.appId === id); return r ? r.down + r.up : 0 }
  const speed = (id: string) => live.map(s => { const r = s.apps.find(a => a.appId === id); return r ? r.down + r.up : 0 })
  const rows = apps.filter(a => a.name.toLowerCase().includes(search.trim().toLowerCase())).sort((a, b) => total(b.id) - total(a.id))
  const busiest = Math.max(1, ...rows.map(a => total(a.id)))
  return (
    <>
      <input type="search" aria-label="Search programs" placeholder="Search programs" value={search} onChange={e => setSearch(e.target.value)} className="field w-full max-w-sm" />
      {problem && <p role="alert" className="panel border border-bad text-sm">{problem}</p>}
      <section className="panel">
        {rows.length === 0 && <p className="text-sm text-dim">No program matches “{search}”.</p>}
        <ul className="divide-y divide-line/60">
          {rows.map(a => {
            const series = speed(a.id)
            return (
              <li key={a.id} className="-mx-2 flex flex-wrap items-center gap-x-4 gap-y-1 rounded-xl px-2 py-3 hover:bg-raised/40">
                <AppIcon name={a.name} />
                <div className="min-w-40 flex-1">
                  <a href={appHref(a.id)} title={a.name} className="block truncate font-medium hover:underline">{a.name}</a>
                  <p className="truncate text-xs text-dim">{a.publisher ?? 'Unknown publisher'}</p>
                  <div aria-hidden className="mt-1.5 h-1 max-w-xs rounded-full bg-raised"><div className="h-full rounded-full bg-accent" style={{ width: `${total(a.id) / busiest * 100}%` }} /></div>
                  {a.protected && bridge.canBlock && <p className="text-xs text-warn">{a.protectedReason ?? PROTECTED_REASON}</p>}
                </div>
                <span className="hidden sm:block"><Sparkline values={series} /></span>
                <p className="w-28 text-right text-sm">{series.length ? formatSpeed(series[series.length - 1]) : 'Waiting'}<span className="block text-xs text-dim">{formatBytes(total(a.id))} today</span></p>
                <BlockSwitch app={a} onError={setProblem} onChanged={q.reload} />
              </li>
            )
          })}
        </ul>
      </section>
    </>
  )
}
