import { createContext, useCallback, useContext, useEffect, useState, type ReactNode } from 'react'
import type { GuardBridge, LiveSample } from './types'

const Bridge = createContext<GuardBridge | null>(null)
const Live = createContext<LiveSample[]>([])

export function BridgeProvider({ bridge, children }: { bridge: GuardBridge; children: ReactNode }) {
  const [samples, setSamples] = useState<LiveSample[]>([])
  useEffect(() => {
    let stale: ReturnType<typeof setTimeout>
    setSamples([])
    const stop = bridge.subscribe(s => {
      setSamples(all => [...all.slice(-59), s])
      clearTimeout(stale)
      // never leave old speeds on screen once the engine goes quiet
      stale = setTimeout(() => setSamples([]), 5000)
    })
    return () => { clearTimeout(stale); stop() }
  }, [bridge])
  return <Bridge.Provider value={bridge}><Live.Provider value={samples}>{children}</Live.Provider></Bridge.Provider>
}

export function useBridge(): GuardBridge {
  const bridge = useContext(Bridge)
  if (!bridge) throw new Error('BridgeProvider is missing')
  return bridge
}

export const useLive = () => useContext(Live)

export function useQuery<T>(load: () => Promise<T>, deps: unknown[]) {
  const [state, setState] = useState<{ data: T | null; error: string | null }>({ data: null, error: null })
  const [version, setVersion] = useState(0)
  useEffect(() => {
    let current = true
    load().then(
      data => current && setState({ data, error: null }),
      (e: unknown) => current && setState({ data: null, error: e instanceof Error ? e.message : String(e) }),
    )
    return () => { current = false }
    // the caller's deps decide when to load again
  }, [...deps, version])
  const reload = useCallback(() => setVersion(v => v + 1), [])
  return { ...state, reload }
}
