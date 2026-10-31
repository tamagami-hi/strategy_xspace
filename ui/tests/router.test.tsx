import { screen } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import { renderAt } from './support/routed'

describe('the router', () => {
  it('renders the shell and, for a signed-in user, the home page at /', async () => {
    renderAt('/', {})
    expect(await screen.findByRole('heading', { level: 1, name: 'StrategySpace' })).toBeInTheDocument()
    expect(await screen.findByText('Service: ok')).toBeInTheDocument()
  })
})
