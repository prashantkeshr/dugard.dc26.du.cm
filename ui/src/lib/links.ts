export const appHref = (id: string) => `#apps/${encodeURIComponent(id)}`

export function appIdFromHash(hash: string): string | null {
  const slash = hash.indexOf('/')
  if (slash < 0) return null
  const raw = hash.slice(slash + 1)
  try { return decodeURIComponent(raw) || null } catch { return raw }
}
