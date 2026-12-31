import { render, screen, within, act } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { BridgeProvider } from '../src/bridge/context'
import { createSampleBridge } from '../src/bridge/sample'
import { countryPoint } from '../src/map/countries'
import Overview from '../src/screens/Overview'

const show = (bridge = createSampleBridge()) => render(<BridgeProvider bridge={bridge}><Overview /></BridgeProvider>)

test('countryPoint', () => {
  const [lon, lat] = countryPoint('IN')!
  expect(lon).toBeGreaterThan(68); expect(lon).toBeLessThan(97)
  expect(lat).toBeGreaterThan(8); expect(lat).toBeLessThan(37)
  expect(countryPoint('SG')).not.toBeNull()
  expect(countryPoint('ZZ')).toBeNull()
})
test('shows protection, total and top programs', async () => {
  show()
  expect(await screen.findByText('Protection is on')).toBeInTheDocument()
  expect(screen.getByTestId('today-total')).toHaveTextContent(/[KMG]B/)
  expect(within(screen.getByRole('list', { name: 'Busiest programs today' })).getAllByRole('listitem')).toHaveLength(5)
  expect(within(await screen.findByRole('list', { name: 'Countries your programs reach' })).getAllByRole('listitem').length).toBeGreaterThan(1)
})
test('shows live speeds', async () => {
  vi.useFakeTimers({ shouldAdvanceTime: true })
  show()
  await screen.findByText('Protection is on')
  act(() => { vi.advanceTimersByTime(2000) })
  expect(screen.getByTestId('live-down')).toHaveTextContent('/s')
  expect(screen.getByTestId('live-up')).toHaveTextContent('/s')
  vi.useRealTimers()
})
test('pause and resume', async () => {
  const bridge = createSampleBridge()
  const spy = vi.spyOn(bridge, 'setProtection')
  show(bridge)
  await userEvent.click(await screen.findByRole('button', { name: 'Pause protection' }))
  expect(spy).toHaveBeenCalledWith(false)
  expect(await screen.findByRole('button', { name: 'Resume protection' })).toBeInTheDocument()
})
test('can switch to the globe', async () => {
  show()
  await userEvent.click(await screen.findByRole('button', { name: 'Globe' }))
  expect(screen.getByRole('img', { name: /Globe/ })).toBeInTheDocument()
})
