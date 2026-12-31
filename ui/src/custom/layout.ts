import { useEffect, useState } from 'react'
import { readStored, writeStored } from '../lib/storage'

export const SECTIONS = ['flow', 'top', 'map', 'terminal'] as const
export type SectionId = (typeof SECTIONS)[number]
export const SECTION_NAMES: Record<SectionId, string> = { flow: 'Live traffic', top: 'Busiest programs', map: 'Map', terminal: 'Terminal' }
export const ACCENTS: Record<string, { name: string; dark: string; light: string }> = {
  violet: { name: 'Violet', dark: '150 135 255', light: '92 74 214' },
  teal: { name: 'Teal', dark: '64 196 190', light: '12 122 118' },
  pink: { name: 'Pink', dark: '236 130 190', light: '170 52 120' },
  gold: { name: 'Gold', dark: '226 180 80', light: '138 98 8' },
}
export interface Layout { order: SectionId[]; hidden: SectionId[]; accent: string; motion: boolean }

export function parseLayout(raw: unknown): Layout {
  const v = (raw && typeof raw === 'object' ? raw : {}) as Record<string, unknown>
  const ids = (list: unknown): SectionId[] => (Array.isArray(list) ? [...new Set(list.filter((x): x is SectionId => SECTIONS.includes(x)))] : [])
  const order = ids(v.order)
  return {
    order: [...order, ...SECTIONS.filter(s => !order.includes(s))],
    hidden: ids(v.hidden),
    accent: typeof v.accent === 'string' && Object.hasOwn(ACCENTS, v.accent) ? v.accent : 'violet',
    motion: v.motion !== false,
  }
}

export function useLayout(): [Layout, (next: Layout) => void] {
  const [layout, setLayout] = useState(() => readStored('guard.layout', parseLayout, parseLayout(null)))
  useEffect(() => writeStored('guard.layout', layout), [layout])
  return [layout, setLayout]
}

/** The accent is a CSS variable per theme; index.css picks the right one. */
export function applyAccent(accent: string) {
  const a = ACCENTS[accent] ?? ACCENTS.violet
  document.documentElement.style.setProperty('--accent-dark', a.dark)
  document.documentElement.style.setProperty('--accent-light', a.light)
}
