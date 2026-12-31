import { ACCENTS, SECTION_NAMES, type Layout, type SectionId } from './layout'

export default function Customize({ layout, onChange }: { layout: Layout; onChange: (next: Layout) => void }) {
  const move = (i: number, by: number) => {
    const order = [...layout.order]
    ;[order[i], order[i + by]] = [order[i + by], order[i]]
    onChange({ ...layout, order })
  }
  const toggle = (id: SectionId) => onChange({ ...layout, hidden: layout.hidden.includes(id) ? layout.hidden.filter(x => x !== id) : [...layout.hidden, id] })
  return (
    <section aria-label="Customize overview" className="panel grid gap-6 md:grid-cols-2">
      <ul className="space-y-2">
        {layout.order.map((id, i) => (
          <li key={id} className="flex items-center gap-2 text-sm">
            <label className="flex flex-1 items-center gap-2">
              <input type="checkbox" className="h-4 w-4 accent-accent" aria-label={`Show ${SECTION_NAMES[id]}`} checked={!layout.hidden.includes(id)} onChange={() => toggle(id)} />{SECTION_NAMES[id]}
            </label>
            <button type="button" className="btn" disabled={i === 0} aria-label={`Move ${SECTION_NAMES[id]} up`} onClick={() => move(i, -1)}>↑</button>
            <button type="button" className="btn" disabled={i === layout.order.length - 1} aria-label={`Move ${SECTION_NAMES[id]} down`} onClick={() => move(i, 1)}>↓</button>
          </li>
        ))}
      </ul>
      <div className="space-y-3">
        <div role="group" aria-label="Highlight colour" className="flex flex-wrap gap-2">
          {Object.entries(ACCENTS).map(([id, a]) => (
            <button key={id} type="button" className="btn flex items-center gap-2" aria-pressed={layout.accent === id} onClick={() => onChange({ ...layout, accent: id })}>
              <i className="h-3 w-3 rounded-full" style={{ background: `rgb(${a.dark})` }} />{a.name}
            </button>
          ))}
        </div>
        <label className="flex items-center gap-2 text-sm">
          <input type="checkbox" className="h-4 w-4 accent-accent" checked={layout.motion} onChange={() => onChange({ ...layout, motion: !layout.motion })} />Turn the globe on its own
        </label>
      </div>
    </section>
  )
}
