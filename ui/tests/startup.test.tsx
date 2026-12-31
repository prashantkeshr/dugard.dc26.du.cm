import { render, screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { BridgeProvider } from '../src/bridge/context'
import { createEngineBridge } from '../src/bridge/engine'
import Settings from '../src/screens/Settings'

const saved: unknown[] = []
const call = async (method: string, params: Record<string, unknown>) => {
  if (method === 'updateSettings') saved.push(params.patch)
  if (method === 'settings') return { startWithWindows: false, webAccess: true, historyDays: 90, region: 'IN' }
  return null
}

test('the app window can turn on starting with Windows', async () => {
  render(<BridgeProvider bridge={createEngineBridge(call, true)}><Settings /></BridgeProvider>)
  const box = await screen.findByRole('checkbox', { name: /Start with Windows/ })
  expect(box).toBeEnabled()
  await userEvent.click(box)
  expect(saved).toEqual([{ startWithWindows: true }])
})

test('a browser cannot, and says where to do it', async () => {
  render(<BridgeProvider bridge={createEngineBridge(call)}><Settings /></BridgeProvider>)
  expect(await screen.findByRole('checkbox', { name: /change this in the app window/ })).toBeDisabled()
})
