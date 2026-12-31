import type { AppInfo } from '../bridge/types'

/** Every program gets a name that is not empty and not shared with another. */
export function withDisplayNames(apps: AppInfo[]): AppInfo[] {
  const named = apps.map(a => ({ ...a, name: a.name.trim() || a.path.split(/[\\/]/).pop() || 'Unknown program' }))
  const counts = new Map<string, number>()
  for (const a of named) counts.set(a.name, (counts.get(a.name) ?? 0) + 1)
  return named.map(a => (counts.get(a.name)! > 1 ? { ...a, name: `${a.name} (${a.services.join(', ') || a.path})` } : a))
}
