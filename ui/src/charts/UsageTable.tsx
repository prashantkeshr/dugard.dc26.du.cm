import type { Bytes } from '../bridge/types'
import { formatBytes } from '../lib/format'

export default function UsageTable({ rows, caption = 'Usage', heading = 'Name' }: { rows: (Bytes & { key: string; label: string; href?: string; note?: string })[]; caption?: string; heading?: string }) {
  const top = Math.max(1, ...rows.map(r => r.down + r.up))
  return (
    <table aria-label={caption} className="w-full table-fixed text-left text-sm">
      <thead className="text-xs text-dim">
        <tr><th className="w-2/5 pb-2 font-medium">{heading}</th><th className="pb-2 font-medium">Share</th><th className="w-20 pb-2 text-right font-medium">Down</th><th className="w-20 pb-2 text-right font-medium">Up</th></tr>
      </thead>
      <tbody>
        {rows.map(r => (
          <tr key={r.key} className="border-t border-line/60">
            <td className="truncate py-2 pr-3" title={r.label}>{r.href ? <a className="hover:underline" href={r.href}>{r.label}</a> : r.label}</td>
            <td className="pr-3"><div className="h-2 rounded-full bg-accent" style={{ width: `${((r.down + r.up) / top) * 100}%` }} /></td>
            {r.note ? <td colSpan={2} className="text-right text-dim">{r.note}</td> : (
              <>
                <td className="text-right">{formatBytes(r.down)}</td>
                <td className="text-right">{formatBytes(r.up)}</td>
              </>
            )}
          </tr>
        ))}
      </tbody>
    </table>
  )
}
