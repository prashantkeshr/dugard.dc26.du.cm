import type { LiveSample } from '../bridge/types'
import { formatSpeed } from '../lib/format'
import { niceMax } from './UsageChart'

const W = 600, MID = 70

/** The last minute of traffic: downloads rise above the line, uploads hang below, on one scale. */
export default function FlowBand({ samples }: { samples: LiveSample[] }) {
  const max = niceMax(Math.max(0, ...samples.flatMap(s => [s.total.down, s.total.up])))
  const line = (pick: (s: LiveSample) => number, sign: 1 | -1) => {
    const step = W / 59, x0 = W - (samples.length - 1) * step
    return { x0, points: samples.map((s, i) => `${x0 + i * step},${MID - sign * (pick(s) / max) * (MID - 4)}`).join(' L') }
  }
  const series = samples.length < 2 ? [] : ([['down', 1], ['up', -1]] as const).map(([key, sign]) => ({ key, ...line(s => s.total[key], sign) }))
  return (
    <figure>
      <svg role="img" aria-label={`Traffic over the last minute, scale up to ${formatSpeed(max)}`} viewBox={`0 0 ${W} ${MID * 2}`} preserveAspectRatio="none" className="h-36 w-full">
        {[0.25, 0.75].map(f => <line key={f} x1="0" x2={W} y1={MID * 2 * f} y2={MID * 2 * f} className="stroke-line/50" strokeDasharray="3 5" vectorEffect="non-scaling-stroke" />)}
        {series.map(s => (
          <g key={s.key}>
            <path d={`M${s.x0},${MID} L${s.points} L${W},${MID}Z`} className={s.key === 'down' ? 'fill-down/30' : 'fill-up/30'} />
            <path d={`M${s.points}`} fill="none" strokeWidth="2" strokeLinejoin="round" className={s.key === 'down' ? 'stroke-down' : 'stroke-up'} vectorEffect="non-scaling-stroke" />
          </g>
        ))}
        <line x1="0" x2={W} y1={MID} y2={MID} className="stroke-line" vectorEffect="non-scaling-stroke" />
      </svg>
      <figcaption className="flex justify-between text-[11px] text-dim"><span>1 minute ago</span><span>Scale {formatSpeed(max)}</span><span>Now</span></figcaption>
    </figure>
  )
}
