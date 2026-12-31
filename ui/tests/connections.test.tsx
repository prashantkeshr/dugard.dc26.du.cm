import { render, screen, within, act } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { BridgeProvider } from '../src/bridge/context'
import { createSampleBridge } from '../src/bridge/sample'
import type { Connection, GuardBridge } from '../src/bridge/types'
import Connections from '../src/screens/Connections'
import ConnectionWeb from '../src/charts/ConnectionWeb'

const conn = (i: number, over: Partial<Connection> = {}): Connection => ({ id: `c${i}`, appId: 'chrome', host: `h${i}.example.com`, address: `10.0.0.${i}`, port: 443, protocol: 'tcp', country: 'US', at: i, blocked: false, ...over })
const show = (bridge: GuardBridge) => render(<BridgeProvider bridge={bridge}><Connections /></BridgeProvider>)

test('feed shows program, host or address, country and status', async () => {
  const bridge = createSampleBridge()
  bridge.connections = async () => [conn(1), conn(2, { host: null, blocked: true, appId: 'steam' })]
  show(bridge)
  const table = await screen.findByRole('table', { name: 'Live connections' })
  const [, first, second] = within(table).getAllByRole('row')
  expect(first).toHaveTextContent('Google Chrome'); expect(first).toHaveTextContent('h1.example.com'); expect(first).toHaveTextContent('US'); expect(first).toHaveTextContent('Allowed')
  expect(second).toHaveTextContent('10.0.0.2'); expect(second).toHaveTextContent('Blocked')
  await userEvent.selectOptions(screen.getByRole('combobox', { name: 'Program' }), 'steam')
  expect(within(table).getAllByRole('row')).toHaveLength(2)
})
test('connection web caps hosts and counts the rest', () => {
  render(<ConnectionWeb rows={Array.from({ length: 45 }, (_, i) => conn(i))} apps={[]} />)
  expect(screen.getAllByTestId('host-node')).toHaveLength(40)
  expect(screen.getAllByTestId('app-node')).toHaveLength(1)
  expect(screen.getByText('+5 more')).toBeInTheDocument()
})
test('pause freezes the feed', async () => {
  vi.useFakeTimers({ shouldAdvanceTime: true })
  const bridge = createSampleBridge()
  let n = 1
  bridge.connections = async () => [conn(n)]
  show(bridge)
  await screen.findByRole('cell', { name: 'h1.example.com' })
  n = 2
  await act(async () => { await vi.advanceTimersByTimeAsync(2100) })
  expect(screen.getByRole('cell', { name: 'h2.example.com' })).toBeInTheDocument()
  await userEvent.click(screen.getByRole('button', { name: 'Pause' }))
  n = 3
  await act(async () => { await vi.advanceTimersByTimeAsync(4000) })
  expect(screen.getByRole('cell', { name: 'h2.example.com' })).toBeInTheDocument()
  vi.useRealTimers()
})
