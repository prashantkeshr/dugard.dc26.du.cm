import { render, screen } from '@testing-library/react'
import WorldMap from '../src/map/WorldMap'

test('lines on the flat map stay inside the picture', () => {
  render(<WorldMap home="IN" targets={[{ country: 'US', count: 3 }]} />)
  const svg = screen.getByRole('img', { name: /World map/ })
  const link = svg.querySelector('[data-link="US"]')!
  const numbers = link.getAttribute('d')!.match(/-?\d+(\.\d+)?/g)!.map(Number)
  const ys = numbers.filter((_, i) => i % 2 === 1)
  expect(Math.min(...ys)).toBeGreaterThan(20)
})
