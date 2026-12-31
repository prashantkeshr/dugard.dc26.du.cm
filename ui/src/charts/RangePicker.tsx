import type { Range } from '../bridge/types'

export const RANGES: [Range, string][] = [['today', 'Today'], ['7d', '7 days'], ['30d', '30 days'], ['90d', '90 days']]

export default function RangePicker({ value, onChange }: { value: Range; onChange: (r: Range) => void }) {
  return (
    <div role="group" aria-label="Time range" className="flex flex-wrap gap-1">
      {RANGES.map(([id, name]) => <button key={id} type="button" className="btn" aria-pressed={id === value} onClick={() => onChange(id)}>{name}</button>)}
    </div>
  )
}
