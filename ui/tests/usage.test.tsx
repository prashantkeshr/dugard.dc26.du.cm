import { render, screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { BridgeProvider } from '../src/bridge/context'
import { createSampleBridge } from '../src/bridge/sample'
import { niceMax } from '../src/charts/UsageChart'
import Usage from '../src/screens/Usage'
import { formatBytes } from '../src/lib/format'

const now = () => new Date('2026-12-31T15:30:00').getTime()
const show = (bridge = createSampleBridge({ now })) => render(<BridgeProvider bridge={bridge}><Usage /></BridgeProvider>)

test('niceMax', () => {
  expect(niceMax(0)).toBe(1048576)
  expect(niceMax(3 * 1024 ** 2)).toBe(5 * 1024 ** 2)
})
test('range buttons follow the choice', async () => {
  show()
  for (const name of ['Today', '7 days', '30 days', '90 days']) {
    const button = screen.getByRole('button', { name })
    await userEvent.click(button)
    expect(button).toHaveAttribute('aria-pressed', 'true')
  }
})
test('table shows the same total and programs are largest first', async () => {
  const bridge = createSampleBridge({ now })
  const u = await bridge.usage('7d')
  show(bridge)
  const total = formatBytes(u.total.down + u.total.up)
  expect(await screen.findByTestId('total')).toHaveTextContent(total)
  await userEvent.click(screen.getByRole('button', { name: 'Table' }))
  expect(screen.getByTestId('total')).toHaveTextContent(total)
  expect(screen.getByRole('table', { name: 'Usage over time' })).toBeInTheDocument()
  const rows = within(screen.getByRole('table', { name: 'Usage by program' })).getAllByRole('row').slice(1)
  const apps = await bridge.apps()
  const top = [...u.byApp].sort((a, b) => b.down + b.up - a.down - a.up)[0]
  expect(rows[0]).toHaveTextContent(apps.find(a => a.id === top.appId)!.name)
})
test('empty history says so', async () => {
  show(createSampleBridge({ now, empty: true }))
  expect(await screen.findByText('No data yet')).toBeInTheDocument()
  expect(document.body.textContent).not.toContain('NaN')
})
test('engine failure shows an alert', async () => {
  show(createSampleBridge({ fail: true }))
  expect(await screen.findByRole('alert')).toBeInTheDocument()
})
