import { Icon } from './Icons'

export const SCREENS = [
  ['overview', 'Overview'], ['usage', 'Data usage'], ['apps', 'Apps'],
  ['connections', 'Connections'], ['blocked', 'Blocked'], ['settings', 'Settings'], ['help', 'Help'],
] as const
export type ScreenId = (typeof SCREENS)[number][0]

export default function Nav({ current, onPick }: { current: ScreenId; onPick: (id: ScreenId) => void }) {
  return (
    <nav aria-label="Screens" className="flex gap-1 overflow-x-auto md:flex-col">
      {SCREENS.map(([id, name]) => (
        <button key={id} type="button" aria-current={id === current ? 'page' : undefined} onClick={() => onPick(id)}
          className={`flex items-center gap-3 whitespace-nowrap rounded-xl px-3 py-2.5 text-left text-sm transition-colors ${id === current ? 'bg-accent/15 font-semibold text-ink' : 'text-dim hover:bg-raised/60 hover:text-ink'}`}>
          <span className={id === current ? 'text-accent' : ''}><Icon name={id} /></span>
          {name}
        </button>
      ))}
    </nav>
  )
}
