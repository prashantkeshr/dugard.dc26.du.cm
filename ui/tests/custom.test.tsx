import { render, screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { BridgeProvider } from '../src/bridge/context'
import { createSampleBridge } from '../src/bridge/sample'
import { parseLayout, SECTIONS } from '../src/custom/layout'
import { runCommand } from '../src/custom/commands'
import Overview from '../src/screens/Overview'

beforeEach(() => localStorage.clear())

test.each(['junk', null, 42, { order: ['nope'], accent: 'x', motion: 'y' }])('parseLayout(%j) falls back', raw => {
  expect(parseLayout(raw)).toEqual({ order: [...SECTIONS], hidden: [], accent: 'violet', motion: true })
})
test('corrupt storage still renders the overview', async () => {
  localStorage.setItem('guard.layout', '{not json')
  localStorage.setItem('guard.theme', '{not json')
  render(<BridgeProvider bridge={createSampleBridge()}><Overview /></BridgeProvider>)
  expect(await screen.findByText('Protection is on')).toBeInTheDocument()
})
test('hiding and reordering persist', async () => {
  const bridge = createSampleBridge()
  const view = () => render(<BridgeProvider bridge={bridge}><Overview /></BridgeProvider>)
  const first = view()
  await userEvent.click(await screen.findByRole('button', { name: 'Customize' }))
  await userEvent.click(screen.getByRole('checkbox', { name: 'Show Map' }))
  await userEvent.click(screen.getByRole('button', { name: 'Move Busiest programs up' }))
  first.unmount()
  view()
  await screen.findByText('Protection is on')
  expect(screen.queryByText('Where your programs connect')).not.toBeInTheDocument()
  const text = document.body.textContent!
  expect(text.indexOf('Busiest programs today')).toBeLessThan(text.indexOf('Protection is on'))
})
test('commands', async () => {
  const b = createSampleBridge()
  const run = (line: string) => runCommand(line, b)
  expect(await run('help')).toContain('usage')
  expect(await run('usage 7d')).toMatch(/[KMG]B/)
  expect(await run('usage forever')).toContain('today, 7d, 30d or 90d')
  expect(await run('top')).toMatch(/[KMG]B/)
  expect(await run('block chrome')).toBe('Blocked Google Chrome')
  expect((await b.apps()).find(a => a.id === 'chrome')!.blocked).toBe(true)
  expect(await run('allow chrome')).toBe('Allowed Google Chrome')
  expect(await run('block nothing')).toBe('No program called "nothing"')
  expect(await run('block dns-client')).toBe('Windows needs this to connect')
  expect(await run('pause')).toBe('Protection paused')
  expect(await run('resume')).toBe('Protection resumed')
  expect(await run('clear')).toBe('')
  expect(await run('dance')).toContain('Unknown command')
})
test('terminal prints answers and clear empties it', async () => {
  render(<BridgeProvider bridge={createSampleBridge()}><Overview /></BridgeProvider>)
  const input = await screen.findByRole('textbox', { name: 'Command' })
  await userEvent.type(input, 'block chrome{Enter}')
  expect(await screen.findByText('Blocked Google Chrome')).toBeInTheDocument()
  await userEvent.type(screen.getByRole('textbox', { name: 'Command' }), 'clear{Enter}')
  expect(screen.queryByText('Blocked Google Chrome')).not.toBeInTheDocument()
})
