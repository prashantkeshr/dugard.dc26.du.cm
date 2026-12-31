import { render, screen, within, act, waitFor } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { BridgeProvider } from '../src/bridge/context'
import { createSampleBridge } from '../src/bridge/sample'
import type { GuardBridge } from '../src/bridge/types'
import Apps from '../src/screens/Apps'

beforeEach(() => { location.hash = 'apps' })
const show = (bridge: GuardBridge = createSampleBridge()) => render(<BridgeProvider bridge={bridge}><Apps /></BridgeProvider>)
const row = async (name: RegExp | string) => (await screen.findByRole('link', { name })).closest('li')!

test('rows show name, speed, total and a switch', async () => {
  show()
  const chrome = await row('Google Chrome')
  expect(within(chrome).getByRole('switch', { name: 'Block Google Chrome' })).not.toBeChecked()
  await waitFor(() => expect(chrome).toHaveTextContent(/\/s/), { timeout: 2500 })
  expect(chrome).toHaveTextContent(/today/)
})
test('search narrows the list', async () => {
  show()
  await row('Google Chrome')
  await userEvent.type(screen.getByRole('searchbox'), 'chrome')
  expect(screen.getAllByRole('listitem')).toHaveLength(1)
})
test('blocking calls the engine', async () => {
  const bridge = createSampleBridge()
  const spy = vi.spyOn(bridge, 'setAppBlocked')
  show(bridge)
  const toggle = within(await row('Google Chrome')).getByRole('switch')
  await userEvent.click(toggle)
  expect(spy).toHaveBeenCalledWith('chrome', true)
  expect(toggle).toBeChecked()
})
test('a failed block puts the switch back and says why', async () => {
  const bridge = createSampleBridge()
  bridge.setAppBlocked = () => Promise.reject(new Error('The engine said no'))
  show(bridge)
  const toggle = within(await row('Google Chrome')).getByRole('switch')
  await userEvent.click(toggle)
  expect(await screen.findByRole('alert')).toHaveTextContent('The engine said no')
  expect(toggle).not.toBeChecked()
})
test('protected programs cannot be blocked', async () => {
  show()
  const dns = await row('DNS Client')
  expect(within(dns).getByRole('switch')).toBeDisabled()
  expect(dns).toHaveTextContent('Windows needs this to connect')
})
test('long names keep the full text and missing publisher is said', async () => {
  const bridge = createSampleBridge()
  const long = (await bridge.apps()).find(a => a.id === 'long-name')!
  show(bridge)
  const item = await row(long.name)
  expect(within(item).getByTitle(long.name)).toBeInTheDocument()
  expect(item).toHaveTextContent('Unknown publisher')
})
test('choosing a program opens its details', async () => {
  show()
  await userEvent.click(await screen.findByRole('link', { name: 'Windows Update' }))
  await act(async () => { window.dispatchEvent(new HashChangeEvent('hashchange')) })
  expect(await screen.findByRole('heading', { name: 'Windows Update' })).toBeInTheDocument()
  expect(screen.getByText('C:\\Program Files\\update\\update.exe')).toBeInTheDocument()
  expect(screen.getByText('Microsoft Corporation')).toBeInTheDocument()
  expect(screen.getByText('wuauserv, BITS')).toBeInTheDocument()
  expect(screen.getByRole('button', { name: '30 days' })).toBeInTheDocument()
  expect(screen.getByRole('table', { name: 'Recent connections' })).toBeInTheDocument()
})
