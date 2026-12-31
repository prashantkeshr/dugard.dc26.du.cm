import { geoPath, type GeoProjection } from 'd3-geo'
import { countryPoint, land } from './countries'

export interface Target { country: string; count: number }
export interface MapProps { home: string; targets: Target[] }

export default function Layers({ projection, home, targets }: MapProps & { projection: GeoProjection }) {
  const path = geoPath(projection)
  const from = countryPoint(home)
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
            {from && <path d={path({ type: 'LineString', coordinates: [from, to] }) ?? undefined} className="fill-none stroke-accent" strokeWidth="1.2" />}
            {dot(to, 3 + Math.min(6, Math.sqrt(t.count)), 'fill-accent stroke-surface', t.country)}
          </g>
        )
      })}
      {from && dot(from, 5, 'fill-good stroke-surface', 'home')}
    </>
  )
}
