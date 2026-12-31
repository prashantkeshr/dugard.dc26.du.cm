import { render, screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createEngineBridge } from '../src/bridge/engine'
import App from '../src/shell/App'

const apps = [
  { id: 'a', name: 'Alpha', path: 'C:\\a.exe', publisher: null, services: [], system: false, protected: false, blocked: false },
  { id: 's', name: 'Windows service: BITS', path: 'C:\\s.exe', publisher: null, services: ['BITS'], system: true, protected: true, blocked: false, protectedReason: 'Blocking a single Windows service is not supported yet' },
]
const usage = { range: 'today', since: 0, total: { down: 0, up: 0 }, byApp: [], buckets: [] }
const calls: [string, Record<string, unknown>][] = []
const bridge = (canBlock: boolean) => createEngineBridge(async (method, params) => {
  calls.push([method, params])
  return ({
    status: { source: 'engine', protection: canBlock ? 'on' : 'off', vpnOverridesDns: false, canBlock, problem: null }, apps, usage,
    blockEvents: [], blocklists: [{ id: 'trackers', name: 'Ads and trackers', kind: 'trackers', enabled: false, domains: 30 }],
    live: { at: 0, total: { down: 0, up: 0 }, apps: [] },
  } as Record<string, unknown>)[method] ?? null
})
beforeEach(() => { localStorage.clear(); location.hash = ''; calls.length = 0 })
const open = async (canBlock: boolean, name: string) => {
  render(<App bridge={bridge(canBlock)} />)
  await userEvent.click(screen.getByRole('button', { name }))
}

test('an engine that can block offers switches and says why not', async () => {
  await open(true, 'Apps')
  expect(await screen.findByRole('switch', { name: 'Block Windows service: BITS' })).toBeDisabled()
  expect(screen.getByText('Blocking a single Windows service is not supported yet')).toBeInTheDocument()
  await userEvent.click(screen.getByRole('switch', { name: 'Block Alpha' }))
  expect(calls).toContainEqual(['setAppBlocked', { id: 'a', blocked: true }])
})
test('lists can be switched on', async () => {
  await open(true, 'Blocked')
  await userEvent.click(await screen.findByRole('switch', { name: 'Ads and trackers' }))
  expect(calls).toContainEqual(['setListEnabled', { id: 'trackers', enabled: true }])
})
test('an engine that cannot block offers nothing to switch', async () => {
  await open(false, 'Blocked')
  expect(await screen.findByText(/needs the engine to run as administrator/)).toBeInTheDocument()
  expect(screen.queryByRole('switch')).not.toBeInTheDocument()
})
