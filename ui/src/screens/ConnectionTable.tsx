import type { AppInfo, Connection } from '../bridge/types'
import { useBridge } from '../bridge/context'

export default function ConnectionTable({ rows, apps, caption }: { rows: Connection[]; apps: AppInfo[]; caption: string }) {
  // without blocking, Guard only sees connections; it does not allow them
  const { canBlock } = useBridge()
  return (
    <table aria-label={caption} className="w-full table-fixed text-left text-sm">
      <thead className="text-xs text-dim"><tr><th className="pb-2 font-medium">Program</th><th className="pb-2 font-medium">Connected to</th><th className="w-20 pb-2 font-medium">Country</th>{canBlock && <th className="w-20 pb-2 font-medium">Status</th>}</tr></thead>
      <tbody>
        {rows.map(c => {
          const name = apps.find(a => a.id === c.appId)?.name ?? c.appId
          return (
            <tr key={c.id} className="border-t border-line/60">
              <td className="truncate py-2 pr-3" title={name}>{name}</td>
              <td className="truncate pr-3" title={`${c.address}:${c.port} ${c.protocol.toUpperCase()}`}>{c.host ?? c.address}</td>
              <td>{c.country ?? 'Unknown'}</td>
              {canBlock && <td className={c.blocked ? 'text-bad' : 'text-good'}>{c.blocked ? 'Blocked' : 'Allowed'}</td>}
            </tr>
          )
        })}
        {rows.length === 0 && <tr><td colSpan={canBlock ? 4 : 3} className="py-3 text-dim">No connections yet.</td></tr>}
      </tbody>
    </table>
  )
}
