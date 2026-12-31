import { render, screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { BridgeProvider } from '../src/bridge/context'
import { createSampleBridge } from '../src/bridge/sample'
import type { GuardBridge } from '../src/bridge/types'
import Blocked from '../src/screens/Blocked'
import Settings from '../src/screens/Settings'
import type { ReactNode } from 'react'

const show = (node: ReactNode, bridge: GuardBridge) => render(<BridgeProvider bridge={bridge}>{node}</BridgeProvider>)

test('blocked count and hosts follow the range', async () => {
  const bridge = createSampleBridge()
  show(<Blocked />, bridge)
  expect(await screen.findByTestId('blocked-count')).toHaveTextContent(String((await bridge.blockEvents('7d')).length))
  expect(within(screen.getByRole('list', { name: 'Most blocked' })).getAllByRole('listitem').length).toBeGreaterThan(0)
  await userEvent.click(screen.getByRole('button', { name: 'Today' }))
  expect(await screen.findByText(String((await bridge.blockEvents('today')).length))).toBeInTheDocument()
  expect(screen.getByRole('table', { name: 'Blocked by day and hour' })).toBeInTheDocument()
})
test('list switches call the engine and telemetry warns', async () => {
  const bridge = createSampleBridge()
  const spy = vi.spyOn(bridge, 'setListEnabled')
  show(<Blocked />, bridge)
  const toggle = await screen.findByRole('switch', { name: 'Windows telemetry' })
  expect(screen.queryByText('This can stop some Windows features or updates')).not.toBeInTheDocument()
  await userEvent.click(toggle)
  expect(spy).toHaveBeenCalledWith('telemetry-windows', true)
  expect(await screen.findByText('This can stop some Windows features or updates')).toBeInTheDocument()
})
test('settings save', async () => {
  const bridge = createSampleBridge()
  const spy = vi.spyOn(bridge, 'updateSettings')
  show(<Settings />, bridge)
  await userEvent.click(await screen.findByRole('checkbox', { name: 'Allow opening in a web browser on this PC' }))
  expect(spy).toHaveBeenCalledWith({ webAccess: false })
  await userEvent.selectOptions(screen.getByRole('combobox', { name: 'Keep history for' }), '30')
  expect(spy).toHaveBeenCalledWith({ historyDays: 30 })
})
test('clearing history asks first', async () => {
  const bridge = createSampleBridge()
  const spy = vi.spyOn(bridge, 'clearHistory')
  show(<Settings />, bridge)
  await userEvent.click(await screen.findByRole('button', { name: 'Clear history' }))
  expect(spy).not.toHaveBeenCalled()
  await userEvent.click(screen.getByRole('button', { name: 'Yes, delete it' }))
  expect(spy).toHaveBeenCalledOnce()
})
