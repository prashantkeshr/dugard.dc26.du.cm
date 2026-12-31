import { geoOrthographic } from 'd3-geo'
import { useEffect, useRef, useState } from 'react'
import { countryPoint } from './countries'
import Layers, { type MapProps } from './Layers'

export default function Globe({ motion = true, ...props }: MapProps & { motion?: boolean }) {
  const start = countryPoint(props.home) ?? [0, 0]
  const [rotate, setRotate] = useState<[number, number]>([-start[0], -start[1] / 2])
  const drag = useRef<{ x: number; y: number } | null>(null)
  const still = !motion || (typeof matchMedia === 'function' && matchMedia('(prefers-reduced-motion: reduce)').matches)
  useEffect(() => {
    if (still) return
    const timer = setInterval(() => { if (!drag.current) setRotate(([l, p]) => [l + 0.25, p]) }, 50)
    return () => clearInterval(timer)
  }, [still])
  const projection = geoOrthographic().fitSize([400, 400], { type: 'Sphere' }).rotate(rotate)
  return (
    <svg role="img" aria-label="Globe of where your programs connect. Drag to turn it." viewBox="0 0 400 400" className="mx-auto w-full max-w-sm cursor-grab touch-none"
      onPointerDown={e => { drag.current = { x: e.clientX, y: e.clientY }; e.currentTarget.setPointerCapture?.(e.pointerId) }}
      onPointerUp={() => { drag.current = null }} onPointerCancel={() => { drag.current = null }}
      onPointerMove={e => {
        const from = drag.current
        if (!from) return
        const dx = e.clientX - from.x, dy = e.clientY - from.y
        drag.current = { x: e.clientX, y: e.clientY }
        setRotate(([l, p]) => [l + dx * 0.4, Math.max(-80, Math.min(80, p - dy * 0.4))])
      }}>
      <circle cx="200" cy="200" r="199" className="fill-bg stroke-line" />
      <Layers projection={projection} {...props} />
    </svg>
  )
}
