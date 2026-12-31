import { render, screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import App from '../src/shell/App'
import { createSampleBridge } from '../src/bridge/sample'

test('help says what to do if the internet stops, where data is and what Guard cannot do', async () => {
  location.hash = ''
  render(<App bridge={createSampleBridge()} />)
  await userEvent.click(screen.getByRole('button', { name: 'Help' }))
  for (const name of ['If the internet stops working', 'Known limits', 'Your data', 'Removing Dhurta Guard'])
    expect(await screen.findByRole('heading', { name })).toBeInTheDocument()
  expect(screen.getByText(/encrypted DNS/)).toBeInTheDocument()
})
