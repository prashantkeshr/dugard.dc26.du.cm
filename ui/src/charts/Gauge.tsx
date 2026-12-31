import { formatSpeed } from '../lib/format'
import { Shield } from '../shell/Icons'

export type GuardState = 'on' | 'idle' | 'paused' | 'watching'
const STATE = { on: ['Protection on', 'On', 'text-good'], idle: ['Nothing chosen to block', 'Ready', 'text-accent'], paused: ['Protection paused', 'Paused', 'text-warn'], watching: ['Monitoring only', 'Watching', 'text-accent'] } as const
const SWEEP = 270

/** Two dials sharing one scale: download outside, upload inside, the guard's state in the middle. */
export default function Gauge({ down, up, max, state }: { down: number | null; up: number | null; max: number; state: GuardState }) {
  const [label, word, tone] = STATE[state]
  const arc = (radius: number, value: number, className: string) => {
    const round = 2 * Math.PI * radius, track = round * SWEEP / 360
    const share = max > 0 ? Math.min(1, value / max) : 0
    return (
      <g transform="rotate(135 100 100)" fill="none" strokeWidth="11" strokeLinecap="round">
        <circle cx="100" cy="100" r={radius} className="stroke-raised" strokeDasharray={`${track} ${round}`} />
        {share > 0.005 && <circle cx="100" cy="100" r={radius} className={`${className} transition-[stroke-dasharray] duration-700`} strokeDasharray={`${track * share} ${round}`} />}
      </g>
    )
  }
  return (
    <div role="img" aria-label={`Downloading ${down === null ? 'not measured' : formatSpeed(down)}, uploading ${up === null ? 'not measured' : formatSpeed(up)}. ${label}`} className="relative h-52 w-52 shrink-0">
      <svg aria-hidden viewBox="0 0 200 200" className="h-full w-full">
        {arc(88, down ?? 0, 'stroke-down')}
        {arc(70, up ?? 0, 'stroke-up')}
      </svg>
      <div aria-hidden className={`absolute inset-0 flex flex-col items-center justify-center gap-1 ${tone}`}>
        <Shield className="h-11 w-11" />
        <span className="text-sm font-semibold">{word}</span>
      </div>
    </div>
  )
}
