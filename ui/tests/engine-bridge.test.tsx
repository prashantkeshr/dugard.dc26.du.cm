import { render, screen, act } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createEngineBridge, httpCall } from '../src/bridge/engine'
import { pickBridge } from '../src/bridge/pick'
import App from '../src/shell/App'

const status = { source: 'engine', protection: 'off', vpnOverridesDns: false, canBlock: false, problem: 'Run as administrator' }
const usage = { range: 'today', since: 0, total: { down: 0, up: 0 }, buckets: [], byApp: [] }
const answers: Record<string, unknown> = {
  status, usage, apps: [{ id: 'a', name: 'Alpha', path: 'C:\\a.exe', publisher: null, services: [], system: false, protected: false, blocked: false }],
  connections: [], blockEvents: [], blocklists: [], settings: { startWithWindows: false, webAccess: true, historyDays: 90, region: 'IN' },
  webLink: 'http://127.0.0.1:19301/auth?t=abc', live: { at: 0, total: { down: 0, up: 0 }, apps: [] },
}
const fake = () => createEngineBridge(async m => answers[m])
beforeEach(() => { localStorage.clear(); location.hash = '' })
afterEach(() => { vi.useRealTimers(); vi.unstubAllGlobals(); document.head.innerHTML = '' })

test('a plain page is the demo; an engine-served page is never sample data', async () => {
  expect((await pickBridge().status()).source).toBe('sample')
  document.head.innerHTML = '<meta name="guard-engine" content="1">'
  vi.stubGlobal('fetch', vi.fn().mockResolvedValue({ json: async () => ({ error: 'no session' }) }))
  await expect(pickBridge().status()).rejects.toThrow('no session')
})
test('the native window talks to the engine', () => {
  vi.stubGlobal('__TAURI_INTERNALS__', {})
  expect(pickBridge().canBlock).toBe(false)
})
test('web calls post the method and unwrap the answer', async () => {
  const fetch = vi.fn().mockResolvedValue({ json: async () => ({ ok: 5 }) })
  vi.stubGlobal('fetch', fetch)
  expect(await httpCall('usage', { range: 'today' })).toBe(5)
  expect(fetch).toHaveBeenCalledWith('/api/usage', expect.objectContaining({ method: 'POST', body: '{"range":"today"}' }))
})
test('live samples are polled; empty and failed polls give none', async () => {
  vi.useFakeTimers()
  let next: () => unknown = () => ({ at: 0, total: { down: 0, up: 0 }, apps: [] })
  const seen: unknown[] = []
  const stop = createEngineBridge(async () => next()).subscribe(s => seen.push(s))
  await vi.advanceTimersByTimeAsync(1100)
  next = () => { throw new Error('gone') }
  await vi.advanceTimersByTimeAsync(1100)
  next = () => ({ at: 5, total: { down: 1, up: 1 }, apps: [] })
  await vi.advanceTimersByTimeAsync(1100)
  stop()
  await vi.advanceTimersByTimeAsync(3000)
  expect(seen).toHaveLength(1)
})
test('screens say it only monitors, and offer nothing it cannot do', async () => {
  render(<App bridge={fake()} />)
  expect(await screen.findByText('Monitoring only. Nothing is blocked yet')).toBeInTheDocument()
  expect(await screen.findByText('Run as administrator')).toBeInTheDocument()
  expect(screen.queryByText('Sample data')).not.toBeInTheDocument()
  expect(screen.queryByRole('button', { name: /protection/ })).not.toBeInTheDocument()
  expect(screen.getByText(/no country database/)).toBeInTheDocument()
  await userEvent.click(screen.getByRole('button', { name: 'Apps' }))
  expect(await screen.findByRole('link', { name: 'Alpha' })).toBeInTheDocument()
  expect(screen.queryByRole('switch')).not.toBeInTheDocument()
  await userEvent.click(screen.getByRole('button', { name: 'Blocked' }))
  expect(await screen.findByText(/Blocking needs the engine to run as administrator/)).toBeInTheDocument()
  await userEvent.click(screen.getByRole('button', { name: 'Settings' }))
  expect(await screen.findByRole('checkbox', { name: /Start with Windows/ })).toBeDisabled()
  await act(async () => { await userEvent.click(screen.getByRole('button', { name: 'Get a browser link' })) })
  expect(screen.getByRole('textbox', { name: 'Browser link' })).toHaveValue('http://127.0.0.1:19301/auth?t=abc')
})
