import { useEffect, useState } from 'react'
import { readStored, writeStored } from '../lib/storage'

export type Theme = 'dark' | 'light'

export function useTheme(): [Theme, () => void] {
  const [theme, setTheme] = useState<Theme>(() => readStored<Theme>('guard.theme', v => (v === 'light' || v === 'dark' ? v : null), 'dark'))
  useEffect(() => { document.documentElement.dataset.theme = theme; writeStored('guard.theme', theme) }, [theme])
  return [theme, () => setTheme(t => (t === 'dark' ? 'light' : 'dark'))]
}
