import { useEffect, useMemo, useState } from 'react'
import { pickBridge } from '../bridge/pick'
import type { GuardBridge } from '../bridge/types'
import { BridgeProvider, useLive, useQuery, useBridge } from '../bridge/context'
import { formatSpeed } from '../lib/format'
import Nav, { SCREENS, type ScreenId } from './Nav'
import ErrorNotice from './ErrorNotice'
import ScreenBoundary from './ScreenBoundary'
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
  const Screen = screens[screen]
  const title = SCREENS.find(([id]) => id === screen)![1]

  return (
    <div className="mx-auto flex min-h-screen max-w-[1400px] flex-col gap-4 p-4 md:flex-row">
      <aside className="flex shrink-0 flex-col gap-4 md:sticky md:top-4 md:h-[calc(100vh-2rem)] md:w-44">
        <h1 className="px-3 font-display text-lg font-semibold">Dhurta Guard</h1>
        <Nav current={screen} onPick={pick} />
        <button type="button" className="btn md:mt-auto" onClick={flip}>Use {theme === 'dark' ? 'light' : 'dark'} theme</button>
      </aside>
      <main className="min-w-0 flex-1 space-y-4">
        <header className="flex flex-wrap items-center gap-3">
          <h2 className="font-display text-2xl font-semibold">{title}</h2>
          {status.data?.source === 'sample' && <span className="rounded-full border border-warn px-2.5 py-0.5 text-xs text-warn">Sample data</span>}
          {status.data && last && (
            <p className="ml-auto flex gap-4 text-sm">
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
