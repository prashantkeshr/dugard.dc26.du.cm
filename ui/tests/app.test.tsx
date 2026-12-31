import { render, screen } from '@testing-library/react'
import App from '../src/shell/App'
test('shows the product name', () => {
  render(<App />)
  expect(screen.getByRole('heading', { name: 'Dhurta Guard' })).toBeInTheDocument()
})
