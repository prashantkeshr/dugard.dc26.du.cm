import { geoPath, type GeoProjection } from 'd3-geo'
import { countryPoint, land } from './countries'

export interface Target { country: string; count: number }
export interface MapProps { home: string; targets: Target[] }

export default function Layers({ projection, home, targets, flat }: MapProps & { projection: GeoProjection; flat?: boolean }) {
  const path = geoPath(projection)
  const from = countryPoint(home)
  // A great circle can leave a flat map over the pole, so the flat map draws a gentle arc instead.
  const link = (a: [number, number], b: [number, number]) => {
    if (!flat) return path({ type: 'LineString', coordinates: [a, b] }) ?? undefined
    const [x1, y1] = projection(a)!, [x2, y2] = projection(b)!
    const lift = Math.min(Math.abs(x2 - x1) * 0.15, Math.min(y1, y2) * 0.5)
    return `M${x1},${y1}Q${(x1 + x2) / 2},${Math.min(y1, y2) - lift} ${x2},${y2}`
  }
  const dot = (at: [number, number], r: number, className: string, key: string) =>
    <path key={key} d={path.pointRadius(r)({ type: 'Point', coordinates: at }) ?? undefined} className={className} />
  return (
    <>
      <path d={path(land) ?? undefined} className="fill-raised stroke-line" />
      {targets.map(t => {
        const to = countryPoint(t.country)
        if (!to) return null
        return (
          <g key={t.country}>
            {from && <path data-link={t.country} d={link(from, to)} className="fill-none stroke-accent" strokeWidth="1.2" />}
            {dot(to, 3 + Math.min(6, Math.sqrt(t.count)), 'fill-accent stroke-surface', t.country)}
          </g>
        )
      })}
      {from && dot(from, 5, 'fill-good stroke-surface', 'home')}
    </>
  )
}
