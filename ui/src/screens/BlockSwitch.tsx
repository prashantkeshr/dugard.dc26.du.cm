import { useState } from 'react'
import type { AppInfo } from '../bridge/types'
import { useBridge } from '../bridge/context'
import { errorText } from '../lib/errors'

export const SYSTEM_WARNING = 'This is part of Windows. Blocking it can stop updates or other features.'

export default function BlockSwitch({ app, onError, onChanged }: { app: AppInfo; onError: (message: string | null) => void; onChanged: () => void }) {
  const bridge = useBridge()
  // what the engine last confirmed; follows the query whenever that reloads
  const [known, setKnown] = useState({ from: app, blocked: app.blocked })
  if (known.from !== app) setKnown({ from: app, blocked: app.blocked })
  const [pending, setPending] = useState<boolean | null>(null)
  const [asking, setAsking] = useState(false)
  const checked = pending ?? known.blocked

  if (!bridge.canBlock) return null
  const change = async (next: boolean) => {
    setAsking(false)
    setPending(next)
    onError(null)
    try {
      await bridge.setAppBlocked(app.id, next)
      setKnown({ from: app, blocked: next })
      onChanged()
    } catch (e) {
      onError(errorText(e))
    } finally {
      setPending(null)
    }
  }
  return (
    <div className="flex shrink-0 flex-wrap items-center justify-end gap-2 text-xs text-dim">
      {asking && (
        <span className="flex flex-wrap items-center gap-2">
          <span className="text-warn">{SYSTEM_WARNING}</span>
          <button type="button" className="btn" onClick={() => void change(true)}>Block anyway</button>
          <button type="button" className="btn" onClick={() => setAsking(false)}>Cancel</button>
        </span>
      )}
      <label className="flex items-center gap-2">
        Block
        <input type="checkbox" role="switch" aria-label={`Block ${app.name}`} checked={checked} disabled={app.protected || pending !== null}
          onChange={() => (!checked && app.system ? setAsking(true) : void change(!checked))} className="h-4 w-4 accent-bad" />
      </label>
    </div>
  )
}
