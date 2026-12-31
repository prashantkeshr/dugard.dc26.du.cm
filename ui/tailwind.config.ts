import type { Config } from 'tailwindcss'
const v = (name: string) => `rgb(var(--${name}) / <alpha-value>)`
export default {
  content: ['./index.html', './src/**/*.{ts,tsx}'],
  theme: { extend: { colors: {
    bg: v('bg'), surface: v('surface'), raised: v('raised'), line: v('line'), ink: v('ink'), dim: v('dim'),
    accent: v('accent'), down: v('down'), up: v('up'), good: v('good'), warn: v('warn'), bad: v('bad'),
  }, fontFamily: { sans: ['"Segoe UI Variable Text"', '"Segoe UI"', 'system-ui', 'sans-serif'], display: ['"Segoe UI Variable Display"', '"Segoe UI"', 'system-ui', 'sans-serif'] } } },
  plugins: [],
} satisfies Config
