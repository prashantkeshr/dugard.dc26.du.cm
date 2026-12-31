import { render, screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createEngineBridge } from '../src/bridge/engine'
import App from '../src/shell/App'

const nine = new Date().setHours(0, 0, 0, 0) + 1
const buckets = [0, 1].map(i => ({ start: nine + i * 3_600_000 * 0, down: 0, up: 0, measured: i === 1 }))
const answers: Record<string, unknown> = {
  status: { source: 'engine', protection: 'off', vpnOverridesDns: false, problem: null },
  usage: { range: '7d', since: nine, measuredSince: nine, total: { down: 5, up: 5 }, byApp: [], buckets: [{ ...buckets[0], start: nine - 86_400_000 }, { ...buckets[1], down: 5, up: 5 }] },
  apps: [], connections: [{ id: 'c', appId: 'a', host: 'h.example', address: '1.1.1.1', port: 443, protocol: 'tcp', country: null, at: 0, blocked: false }],
  blockEvents: [], blocklists: [], settings: { startWithWindows: false, webAccess: true, historyDays: 90, region: 'IN' }, live: { at: 0, total: { down: 0, up: 0 }, apps: [] },
}
const open = async (screenName: string) => {
  render(<App bridge={createEngineBridge(async m => answers[m])} />)
  await userEvent.click(screen.getByRole('button', { name: screenName }))
}
beforeEach(() => { localStorage.clear(); location.hash = '' })

test('unmeasured days are called that, not zero', async () => {
  await open('Data usage')
  expect(await screen.findByText(/Counted only while Dhurta Guard's engine is running/)).toBeInTheDocument()
  expect(screen.getByRole('button', { name: /not measured/ })).toBeInTheDocument()
  await userEvent.click(screen.getByRole('button', { name: 'Table' }))
  expect(within(screen.getByRole('table', { name: 'Usage over time' })).getByText('Not measured')).toBeInTheDocument()
})
test('overview says since when it has counted', async () => {
  await open('Overview')
  expect(await screen.findByText(/Counted only while Dhurta Guard's engine is running/)).toBeInTheDocument()
})
test('nothing claims to allow or block', async () => {
  await open('Connections')
  const table = await screen.findByRole('table', { name: 'Live connections' })
  expect(within(table).queryByText('Status')).not.toBeInTheDocument()
  expect(within(table).queryByText('Allowed')).not.toBeInTheDocument()
  expect(screen.queryByText(/were blocked/)).not.toBeInTheDocument()
  await userEvent.click(screen.getByRole('button', { name: 'Settings' }))
  await screen.findByRole('button', { name: 'Clear history' })
  expect(document.body.textContent).not.toMatch(/what was blocked|Blocking the whole app|Guard shows when this happens/)
})
