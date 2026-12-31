import { useEffect, useMemo, useState } from 'react'
import { pickBridge } from '../bridge/pick'
import type { GuardBridge } from '../bridge/types'
import { BridgeProvider, useLive, useQuery, useBridge } from '../bridge/context'
import { formatSpeed } from '../lib/format'
import Nav, { SCREENS, type ScreenId } from './Nav'
import ErrorNotice from './ErrorNotice'
import ScreenBoundary from './ScreenBoundary'
import { Shield } from './Icons'
import { useTheme } from './theme'
import { applyAccent, parseLayout } from '../custom/layout'
import { readStored } from '../lib/storage'
import { screens } from '../screens'

const fromHash = (): ScreenId => SCREENS.find(([id]) => id === location.hash.slice(1).split('/')[0])?.[0] ?? 'overview'

export default function App({ bridge }: { bridge?: GuardBridge }) {
  const active = useMemo(() => bridge ?? pickBridge(), [bridge])
  return <BridgeProvider bridge={active}><Shell /></BridgeProvider>
}

function Shell() {
  const bridge = useBridge()
  const [screen, setScreen] = useState<ScreenId>(fromHash)
  const [theme, flip] = useTheme()
  useEffect(() => applyAccent(readStored('guard.layout', parseLayout, parseLayout(null)).accent), [])
  const status = useQuery(() => bridge.status(), [bridge], 5000)
  const last = useLive().at(-1)
  useEffect(() => {
    const sync = () => setScreen(fromHash())
    addEventListener('hashchange', sync)
    return () => removeEventListener('hashchange', sync)
  }, [])
  const pick = (id: ScreenId) => { location.hash = id; setScreen(id) }
  useEffect(() => { document.documentElement.scrollTop = 0 }, [screen])
  // the one answer a glance should give: am I protected?
  const guard = !status.data ? null
    : status.data.protection === 'on' && status.data.choices === 0 ? ['Ready', 'Choose programs or lists', 'text-accent']
    : status.data.protection === 'on' ? ['Protected', 'Blocking your choices', 'text-good']
    : status.data.protection === 'paused' ? ['Paused', 'Nothing is blocked', 'text-warn']
    : ['Monitoring', 'Measuring, not blocking', 'text-accent']
  const Screen = screens[screen]
  const title = SCREENS.find(([id]) => id === screen)![1]

  return (
    <div className="mx-auto flex min-h-screen max-w-[1440px] flex-col gap-5 p-4 md:flex-row">
      <aside className="panel flex shrink-0 flex-col gap-4 !p-3 md:sticky md:top-4 md:h-[calc(100vh-2rem)] md:w-56">
        <h1 className="flex items-center gap-2.5 px-2 pt-1 font-display text-lg font-semibold"><Shield className="h-7 w-7 text-accent" />Dhurta Guard</h1>
        <Nav current={screen} onPick={pick} />
        <div className="flex flex-col gap-3 md:mt-auto">
          {guard && (
            <div className={`stat flex items-center gap-3 ${guard[2]}`}>
              <Shield className="h-8 w-8 shrink-0" />
              <p className="min-w-0"><span className="block text-sm font-semibold">{guard[0]}</span><span className="block text-xs text-dim">{guard[1]}</span></p>
            </div>
          )}
          <button type="button" className="btn" onClick={flip}>Use {theme === 'dark' ? 'light' : 'dark'} theme</button>
        </div>
      </aside>
      <main className="min-w-0 flex-1 space-y-4">
        <header className="flex min-h-12 flex-wrap items-center gap-3">
          <h2 className="font-display text-2xl font-semibold">{title}</h2>
          {status.data?.source === 'sample' && <span className="rounded-full border border-warn px-2.5 py-0.5 text-xs text-warn">Sample data</span>}
          {status.data && last && (
            <p className="ml-auto flex gap-4 rounded-full border border-line/70 bg-surface px-4 py-1.5 text-sm">
              <span><span className="text-down">↓</span> {formatSpeed(last.total.down)}</span>
              <span><span className="text-up">↑</span> {formatSpeed(last.total.up)}</span>
            </p>
          )}
        </header>
        {status.data?.problem && <p role="alert" className="panel border border-warn text-sm">{status.data.problem}</p>}
        {status.error ? <ErrorNotice message={status.error} onRetry={status.reload} /> : <ScreenBoundary key={screen}><Screen /></ScreenBoundary>}
      </main>
    </div>
  )
}
