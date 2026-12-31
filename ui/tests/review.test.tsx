import { render, screen, within, act, fireEvent, cleanup } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import type { ReactNode } from 'react'
import { BridgeProvider } from '../src/bridge/context'
import { createSampleBridge } from '../src/bridge/sample'
import type { AppInfo, GuardBridge } from '../src/bridge/types'
import App from '../src/shell/App'
import Apps from '../src/screens/Apps'
import Overview from '../src/screens/Overview'
import Connections from '../src/screens/Connections'
import Usage from '../src/screens/Usage'
import Blocked from '../src/screens/Blocked'
import { runCommand } from '../src/custom/commands'

beforeEach(() => { localStorage.clear(); location.hash = '' })
afterEach(() => vi.useRealTimers())

const show = (node: ReactNode, bridge: GuardBridge) => render(<BridgeProvider bridge={bridge}>{node}</BridgeProvider>)
const row = async (name: string) => (await screen.findByRole('link', { name })).closest('li')!
const info = (id: string, name: string, over: Partial<AppInfo> = {}): AppInfo => ({ id, name, path: `C:\\x\\${id}.exe`, publisher: null, services: [], system: false, protected: false, blocked: false, ...over })
const later = <T,>(ms: number, value: T) => new Promise<T>(r => setTimeout(() => r(value), ms))
const tick = (ms: number) => act(async () => { await vi.advanceTimersByTimeAsync(ms) })

test('C1 a block survives searching away and back', async () => {
  show(<Apps />, createSampleBridge())
  await userEvent.click(within(await row('Google Chrome')).getByRole('switch'))
  await userEvent.type(screen.getByRole('searchbox'), 'steam')
  await userEvent.clear(screen.getByRole('searchbox'))
  expect(within(await row('Google Chrome')).getByRole('switch')).toBeChecked()
})
test('I1 a pending block cannot be clicked again', async () => {
  const bridge = createSampleBridge()
  let fail!: (e: Error) => void
  bridge.setAppBlocked = () => new Promise((_, reject) => { fail = reject })
  show(<Apps />, bridge)
  const toggle = within(await row('Google Chrome')).getByRole('switch')
  await userEvent.click(toggle)
  expect(toggle).toBeDisabled()
  await act(async () => fail(new Error('no')))
  expect(toggle).not.toBeChecked()
  expect(toggle).toBeEnabled()
})
test('I2 an engine that dies while a screen is open becomes an error', async () => {
  vi.useFakeTimers()
  const bridge = createSampleBridge()
  show(<Overview />, bridge)
  await tick(100)
  expect(screen.getByText('Protection is on')).toBeInTheDocument()
  bridge.usage = () => new Promise(() => {})
  for (let i = 0; i < 20; i++) await tick(1000)
  expect(screen.getByRole('alert')).toHaveTextContent('not responding')
  expect(screen.queryByText('Protection is on')).not.toBeInTheDocument()
})
test('I2 no sample means waiting, not zero speed', async () => {
  const bridge = createSampleBridge()
  bridge.subscribe = () => () => {}
  show(<Apps />, bridge)
  expect(await row('Google Chrome')).toHaveTextContent('Waiting')
})
test('I3 a failed pause says why', async () => {
  const bridge = createSampleBridge()
  bridge.setProtection = () => Promise.reject('Access denied')
  show(<Overview />, bridge)
  await userEvent.click(await screen.findByRole('button', { name: 'Pause protection' }))
  expect(await screen.findByRole('alert')).toHaveTextContent('Access denied')
})
test('I4 connections load from a slow engine', async () => {
  vi.useFakeTimers()
  const bridge = createSampleBridge()
  const real = await bridge.connections(80)
  bridge.connections = () => later(2500, real)
  show(<Connections />, bridge)
  for (let i = 0; i < 10; i++) await tick(500)
  expect(screen.getByRole('table', { name: 'Live connections' })).toBeInTheDocument()
})
test('I5 old figures are not shown under a new range', async () => {
  const bridge = createSampleBridge()
  const usage = bridge.usage
  show(<Usage />, bridge)
  await screen.findByTestId('total')
  bridge.usage = () => new Promise(() => {})
  await userEvent.click(screen.getByRole('button', { name: 'Today' }))
  expect(screen.queryByTestId('total')).not.toBeInTheDocument()
  bridge.usage = usage
})
test('I6 an error sent as plain text is shown', async () => {
  const bridge = createSampleBridge()
  bridge.setListEnabled = () => Promise.reject('List file is missing')
  show(<Blocked />, bridge)
  await userEvent.click(await screen.findByRole('switch', { name: 'App telemetry' }))
  expect(await screen.findByRole('alert')).toHaveTextContent('List file is missing')
})
test('I7 ids that look like paths still open', async () => {
  const bridge = createSampleBridge()
  bridge.apps = async () => [info('C:\\Program Files\\a b/c#1%.exe', 'Odd Id')]
  location.hash = 'apps'
  show(<Apps />, bridge)
  const link = await screen.findByRole('link', { name: 'Odd Id' })
  await act(async () => { location.hash = link.getAttribute('href')!; window.dispatchEvent(new HashChangeEvent('hashchange')) })
  expect(await screen.findByRole('heading', { name: 'Odd Id' })).toBeInTheDocument()
})
test('I8 a program with no name gets its file name', async () => {
  const bridge = createSampleBridge()
  bridge.apps = async () => [info('helper', '')]
  show(<Apps />, bridge)
  expect(await screen.findByRole('link', { name: 'helper.exe' })).toBeInTheDocument()
})
test('I8 a crashing screen leaves the menu working', async () => {
  const quiet = vi.spyOn(console, 'error').mockImplementation(() => {})
  const bridge = createSampleBridge()
  bridge.apps = async () => null as never
  render(<App bridge={bridge} />)
  await userEvent.click(screen.getByRole('button', { name: 'Apps' }))
  expect(await screen.findByRole('alert')).toBeInTheDocument()
  await userEvent.click(screen.getByRole('button', { name: 'Settings' }))
  expect(await screen.findByRole('button', { name: 'Clear history' })).toBeInTheDocument()
  quiet.mockRestore()
})
test('I9 blocking part of Windows asks first', async () => {
  const bridge = createSampleBridge()
  const spy = vi.spyOn(bridge, 'setAppBlocked')
  show(<Apps />, bridge)
  const item = await row('Windows Update')
  await userEvent.click(within(item).getByRole('switch'))
  expect(spy).not.toHaveBeenCalled()
  await userEvent.click(within(item).getByRole('button', { name: 'Block anyway' }))
  expect(spy).toHaveBeenCalledWith('update', true)
})
test('I9 the terminal asks too', async () => {
  const bridge = createSampleBridge()
  expect(await runCommand('block windows update', bridge)).toContain('block windows update confirm')
  expect((await bridge.apps()).find(a => a.id === 'update')!.blocked).toBe(false)
  expect(await runCommand('block windows update confirm', bridge)).toBe('Blocked Windows Update')
})
test('I11 the terminal echoes at once and scrolls to the newest line', async () => {
  const bridge = createSampleBridge()
  show(<Overview />, bridge)
  const input = await screen.findByRole('textbox', { name: 'Command' })
  const log = screen.getByRole('log')
  Object.defineProperty(log, 'scrollHeight', { value: 900, configurable: true })
  bridge.usage = () => new Promise(() => {})
  fireEvent.change(input, { target: { value: 'usage' } })
  fireEvent.submit(input.closest('form')!)
  expect(within(log).getByText('> usage')).toBeInTheDocument()
  expect(log.scrollTop).toBe(900)
  cleanup()
})
test('I12 programs with the same name stay separate', async () => {
  const bridge = createSampleBridge()
  bridge.apps = async () => [info('chrome', 'Service Host', { services: ['BITS'] }), info('steam', 'Service Host', { services: ['Dnscache'] })]
  show(<Usage />, bridge)
  expect(await screen.findByRole('link', { name: 'Service Host (BITS)' })).toBeInTheDocument()
  expect(screen.getByRole('link', { name: 'Service Host (Dnscache)' })).toBeInTheDocument()
})
