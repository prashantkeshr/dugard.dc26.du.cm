export function readStored<T>(key: string, parse: (raw: unknown) => T | null, fallback: T): T {
  try {
    const text = localStorage.getItem(key)
    return text === null ? fallback : parse(JSON.parse(text)) ?? fallback
  } catch {
    return fallback
  }
}

export function writeStored(key: string, value: unknown): void {
  try { localStorage.setItem(key, JSON.stringify(value)) } catch { /* private mode: keep working without saving */ }
}
