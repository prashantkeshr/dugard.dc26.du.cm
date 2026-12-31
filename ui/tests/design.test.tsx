import { render, screen, within } from '@testing-library/react'
import Gauge from '../src/charts/Gauge'
import App from '../src/shell/App'
import { createSampleBridge } from '../src/bridge/sample'

beforeEach(() => { localStorage.clear(); location.hash = '' })

test('the dial says both speeds and its state in words', () => {
  render(<Gauge down={2 * 1024 ** 2} up={0} max={4 * 1024 ** 2} state="on" />)
  expect(screen.getByRole('img', { name: /Downloading 2\.0 MB\/s, uploading 0 B\/s\. Protection on/ })).toBeInTheDocument()
})
test('the sidebar always shows whether you are protected, and nav names are unchanged', async () => {
  render(<App bridge={createSampleBridge()} />)
  expect(await screen.findByText('Protected')).toBeInTheDocument()
  const nav = screen.getByRole('navigation', { name: 'Screens' })
  expect(within(nav).getByRole('button', { name: 'Data usage' })).toBeInTheDocument()
})
