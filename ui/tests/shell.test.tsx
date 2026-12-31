import { render, screen, within, act } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import App from '../src/shell/App'
import { createSampleBridge } from '../src/bridge/sample'
import { BridgeProvider, useLive } from '../src/bridge/context'

beforeEach(() => { localStorage.clear(); location.hash = '' })

test('every screen has a heading and says it is sample data', async () => {
  render(<App bridge={createSampleBridge()} />)
  const nav = screen.getByRole('navigation')
  for (const name of ['Overview', 'Data usage', 'Apps', 'Connections', 'Blocked', 'Settings']) {
    await userEvent.click(within(nav).getByRole('button', { name }))
    expect(screen.getByRole('heading', { level: 2, name })).toBeInTheDocument()
    expect(await screen.findByText('Sample data')).toBeInTheDocument()
  }
})
test('a failing engine shows an error and no figures', async () => {
  render(<App bridge={createSampleBridge({ fail: true })} />)
  expect((await screen.findAllByRole('alert'))[0]).toHaveTextContent('not responding')
  expect(document.body.textContent).not.toMatch(/\d\s?(B|KB|MB|GB)\b/)
})
test('theme flips and is remembered', async () => {
  const first = render(<App />)
  await userEvent.click(screen.getByRole('button', { name: 'Use light theme' }))
  expect(document.documentElement.dataset.theme).toBe('light')
  first.unmount()
  render(<App />)
  expect(screen.getByRole('button', { name: 'Use dark theme' })).toBeInTheDocument()
})
test('live figures are dropped when samples stop arriving', () => {
  vi.useFakeTimers()
  let push!: (s: any) => void
  const bridge = { ...createSampleBridge(), subscribe: (l: (s: any) => void) => { push = l; return () => {} } }
  function Probe() { return <p>samples {useLive().length}</p> }
  render(<BridgeProvider bridge={bridge}><Probe /></BridgeProvider>)
  act(() => push({ at: 1, total: { down: 1, up: 1 }, apps: [] }))
  expect(screen.getByText('samples 1')).toBeInTheDocument()
  act(() => { vi.advanceTimersByTime(6000) })
  expect(screen.getByText('samples 0')).toBeInTheDocument()
  vi.useRealTimers()
})
