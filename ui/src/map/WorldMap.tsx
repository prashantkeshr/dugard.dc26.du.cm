import { geoNaturalEarth1 } from 'd3-geo'
import Layers, { type MapProps } from './Layers'

export default function WorldMap(props: MapProps) {
  const projection = geoNaturalEarth1().fitSize([800, 400], { type: 'Sphere' })
  return (
    <svg role="img" aria-label="World map of where your programs connect" viewBox="0 0 800 400" className="w-full">
      <Layers flat projection={projection} {...props} />
    </svg>
  )
}
