/** Tauri rejects with plain strings, so an error is not always an Error. */
export const errorText = (e: unknown): string => (e instanceof Error ? e.message : String(e))
