import { screen } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import { renderAt } from './support/routed'

describe('the router', () => {
  it('renders the shell and, for a signed-in user, the home page at /', async () => {
    renderAt('/', {})
    expect(await screen.findByRole('link', { name: 'StrategySpace' })).toBeInTheDocument()
    expect(screen.getByRole('navigation', { name: 'Pages' })).toBeInTheDocument()
    expect(await screen.findByRole('heading', { level: 1, name: 'Overview' })).toBeInTheDocument()
  })
})
