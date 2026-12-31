import { createContext, useCallback, useContext, useEffect, useMemo, useState, type ReactNode } from 'react'
import { errorText } from '../lib/errors'
import { withDisplayNames } from '../lib/names'
import type { GuardBridge, LiveSample } from './types'

const Bridge = createContext<GuardBridge | null>(null)
const Live = createContext<LiveSample[]>([])

export function BridgeProvider({ bridge, children }: { bridge: GuardBridge; children: ReactNode }) {
  const [samples, setSamples] = useState<LiveSample[]>([])
  const named = useMemo<GuardBridge>(() => Object.assign(Object.create(bridge), { apps: () => bridge.apps().then(withDisplayNames) }), [bridge])
  useEffect(() => {
    let stale: ReturnType<typeof setTimeout>
    setSamples([])
    let stop = () => {}
    try {
      stop = bridge.subscribe(sample => {
        setSamples(all => [...all.slice(-59), sample])
        clearTimeout(stale)
        // never leave old speeds on screen once the engine goes quiet
        stale = setTimeout(() => setSamples([]), 5000)
      })
    } catch { /* no live figures: screens show "Waiting" and their own queries report the fault */ }
    return () => { clearTimeout(stale); stop() }
  }, [bridge])
  return <Bridge.Provider value={named}><Live.Provider value={samples}>{children}</Live.Provider></Bridge.Provider>
}

export function useBridge(): GuardBridge {
  const bridge = useContext(Bridge)
  if (!bridge) throw new Error('BridgeProvider is missing')
  return bridge
}

export const useLive = () => useContext(Live)

export const NOT_RESPONDING = 'Dhurta Guard is not responding'
const PATIENCE_MS = 8000

function withDeadline<T>(load: () => Promise<T>): Promise<T> {
  return new Promise((resolve, reject) => {
    const timer = setTimeout(() => reject(new Error(NOT_RESPONDING)), PATIENCE_MS)
    Promise.resolve().then(load).then(resolve, reject).finally(() => clearTimeout(timer))
  })
}

const same = (a: unknown[], b: unknown[]) => a.length === b.length && a.every((v, i) => Object.is(v, b[i]))

/** With `every`, loads again that long after the previous answer, so requests never pile up. */
export function useQuery<T>(load: () => Promise<T>, deps: unknown[], every?: number) {
  const [state, setState] = useState<{ deps: unknown[]; data: T | null; error: string | null }>({ deps, data: null, error: null })
  const [version, setVersion] = useState(0)
  useEffect(() => {
    let current = true
    withDeadline(load).then(
      data => current && setState({ deps, data, error: null }),
      (e: unknown) => current && setState({ deps, data: null, error: errorText(e) }),
    )
    return () => { current = false }
    // the caller's deps decide when to load again
  }, [...deps, version])
  useEffect(() => {
    if (!every) return
    const timer = setTimeout(() => setVersion(v => v + 1), every)
    return () => clearTimeout(timer)
  }, [state, every])
  const reload = useCallback(() => setVersion(v => v + 1), [])
  // an answer to an earlier question is not an answer to this one
  const fresh = same(state.deps, deps)
  return { data: fresh ? state.data : null, error: fresh ? state.error : null, reload }
}
