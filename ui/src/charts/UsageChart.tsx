import { useState } from 'react'
import type { Range, Usage } from '../bridge/types'
import { formatBytes } from '../lib/format'
import { unmeasured } from './Coverage'

/** The next round number at or above the tallest bar, so the axis reads cleanly. */
export function niceMax(bytes: number): number {
  if (!(bytes > 0)) return 1024 ** 2
  const unit = 1024 ** Math.floor(Math.log(bytes) / Math.log(1024))
  return ([1, 2, 5, 10, 20, 50, 100, 200, 500].find(s => s >= bytes / unit) ?? 1024) * unit
}

export const bucketLabel = (start: number, range: Range) => range === 'today'
  ? new Date(start).toLocaleTimeString(undefined, { hour: 'numeric' })
  : new Date(start).toLocaleDateString(undefined, { day: 'numeric', month: 'short' })

export function Legend() {
  return (
    <p className="flex gap-4 text-xs text-dim">
      <span className="flex items-center gap-1.5"><i className="h-2.5 w-2.5 rounded-sm bg-down" />Downloaded</span>
      <span className="flex items-center gap-1.5"><i className="h-2.5 w-2.5 rounded-sm bg-up" />Uploaded</span>
    </p>
  )
}

export default function UsageChart({ buckets, range }: { buckets: Usage['buckets']; range: Range }) {
  const [hover, setHover] = useState<number | null>(null)
  const max = niceMax(Math.max(0, ...buckets.map(b => b.down + b.up)))
  const every = Math.ceil(buckets.length / 7)
  const shown = hover === null ? null : buckets[hover]
  return (
    <figure>
      <div className="flex flex-wrap items-center justify-between gap-2">
        <Legend />
        <p className="h-4 text-xs text-dim" aria-live="polite">
          {shown && `${bucketLabel(shown.start, range)}: ${unmeasured(shown) ? 'not measured' : `${formatBytes(shown.down)} down, ${formatBytes(shown.up)} up`}`}
        </p>
      </div>
      <div className="mt-3 flex gap-2">
        <div className="flex h-48 w-14 shrink-0 flex-col justify-between text-right text-[11px] leading-none text-dim">
          <span>{formatBytes(max)}</span><span>{formatBytes(max / 2)}</span><span>0</span>
        </div>
        <div className="min-w-0 flex-1">
          <div className="relative flex h-48 items-end gap-0.5" onMouseLeave={() => setHover(null)}>
            {[0, 50, 100].map(p => <span key={p} aria-hidden className="absolute inset-x-0 h-px bg-line/60" style={{ bottom: `${p}%` }} />)}
            {buckets.map((b, i) => (
              <button key={b.start} type="button" onMouseEnter={() => setHover(i)} onFocus={() => setHover(i)} onBlur={() => setHover(null)}
                aria-label={`${bucketLabel(b.start, range)}: ${unmeasured(b) ? 'not measured' : `${formatBytes(b.down)} down, ${formatBytes(b.up)} up`}`}
                className="relative z-10 flex h-full min-w-0 flex-1 flex-col items-center justify-end gap-0.5"
                style={{ opacity: hover === null || hover === i ? 1 : 0.45 }}>
                {unmeasured(b) && <span aria-hidden className="h-full w-full max-w-7 rounded border border-dashed border-line" />}
                <span className="w-full max-w-7 rounded-t bg-up" style={{ height: `${(b.up / max) * 100}%` }} />
                <span className="w-full max-w-7 bg-down" style={{ height: `${(b.down / max) * 100}%` }} />
              </button>
            ))}
          </div>
          <div className="mt-1 flex gap-0.5 text-[11px] text-dim">
            {buckets.map((b, i) => <span key={b.start} className="min-w-0 flex-1 whitespace-nowrap">{i % every === 0 ? bucketLabel(b.start, range) : ''}</span>)}
          </div>
        </div>
      </div>
    </figure>
  )
}
