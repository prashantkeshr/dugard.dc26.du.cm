import { useEffect, useState } from 'react'
import type { AppInfo } from '../bridge/types'
import { useBridge } from '../bridge/context'

export default function BlockSwitch({ app, onError }: { app: AppInfo; onError: (message: string | null) => void }) {
  const bridge = useBridge()
  const [blocked, setBlocked] = useState(app.blocked)
  useEffect(() => setBlocked(app.blocked), [app.blocked])
  const toggle = async () => {
    const next = !blocked
    setBlocked(next)
    onError(null)
    try { await bridge.setAppBlocked(app.id, next) } catch (e) {
      setBlocked(!next)
      onError(e instanceof Error ? e.message : String(e))
    }
  }
  return (
    <label className="flex shrink-0 items-center gap-2 text-xs text-dim">
      Block
      <input type="checkbox" role="switch" aria-label={`Block ${app.name}`} checked={blocked} disabled={app.protected} onChange={toggle} className="h-4 w-4 accent-bad" />
    </label>
  )
}
