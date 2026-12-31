export const SCREENS = [
  ['overview', 'Overview'], ['usage', 'Data usage'], ['apps', 'Apps'],
  ['connections', 'Connections'], ['blocked', 'Blocked'], ['settings', 'Settings'],
] as const
export type ScreenId = (typeof SCREENS)[number][0]

export default function Nav({ current, onPick }: { current: ScreenId; onPick: (id: ScreenId) => void }) {
  return (
    <nav aria-label="Screens" className="flex gap-1 overflow-x-auto md:flex-col">
      {SCREENS.map(([id, name]) => (
        <button key={id} type="button" aria-current={id === current ? 'page' : undefined} onClick={() => onPick(id)}
          className={`whitespace-nowrap rounded-lg px-3 py-2 text-left text-sm transition-colors ${id === current ? 'bg-raised font-semibold text-ink' : 'text-dim hover:text-ink'}`}>
          {name}
        </button>
      ))}
    </nav>
  )
}
