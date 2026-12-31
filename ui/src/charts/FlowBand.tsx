import type { LiveSample } from '../bridge/types'
import { formatSpeed } from '../lib/format'
import { niceMax } from './UsageChart'

const W = 600, MID = 70

/** The last minute of traffic: downloads rise above the line, uploads hang below, on one scale. */
export default function FlowBand({ samples }: { samples: LiveSample[] }) {
  const max = niceMax(Math.max(0, ...samples.flatMap(s => [s.total.down, s.total.up])))
  const area = (pick: (s: LiveSample) => number, sign: 1 | -1) => {
    if (samples.length < 2) return ''
    const step = W / 59, x0 = W - (samples.length - 1) * step
    const pts = samples.map((s, i) => `L${x0 + i * step},${MID - sign * (pick(s) / max) * (MID - 4)}`).join('')
    return `M${x0},${MID}${pts}L${W},${MID}Z`
  }
  return (
    <figure>
      <svg role="img" aria-label={`Traffic over the last minute, scale up to ${formatSpeed(max)}`} viewBox={`0 0 ${W} ${MID * 2}`} preserveAspectRatio="none" className="h-36 w-full">
        <path d={area(s => s.total.down, 1)} className="fill-down/70" />
        <path d={area(s => s.total.up, -1)} className="fill-up/70" />
        <line x1="0" x2={W} y1={MID} y2={MID} className="stroke-line" vectorEffect="non-scaling-stroke" />
      </svg>
      <figcaption className="flex justify-between text-[11px] text-dim"><span>1 minute ago</span><span>Scale {formatSpeed(max)}</span><span>Now</span></figcaption>
    </figure>
  )
}
