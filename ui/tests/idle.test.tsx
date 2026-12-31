import { render, screen } from '@testing-library/react'
import { createEngineBridge } from '../src/bridge/engine'
import App from '../src/shell/App'

beforeEach(() => { localStorage.clear(); location.hash = '' })

test('with nothing chosen, nothing claims to be protecting', async () => {
  const answers: Record<string, unknown> = {
    status: { source: 'engine', protection: 'on', canBlock: true, choices: 0, vpnOverridesDns: false, problem: null },
    usage: { range: 'today', since: 0, total: { down: 0, up: 0 }, byApp: [], buckets: [] },
    apps: [], connections: [], settings: { startWithWindows: false, webAccess: true, historyDays: 90, region: 'IN' }, live: { at: 0, total: { down: 0, up: 0 }, apps: [] },
  }
  render(<App bridge={createEngineBridge(async m => answers[m])} />)
  expect(await screen.findByText('Ready to block. Nothing is chosen yet')).toBeInTheDocument()
  expect(screen.getByText('Choose programs or lists')).toBeInTheDocument()
  expect(screen.queryByText('Protected')).not.toBeInTheDocument()
  expect(screen.queryByText('Protection is on')).not.toBeInTheDocument()
})
