import { act, screen, waitFor } from '@testing-library/react'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { renderAt } from './support/routed'

const LEFT_AT = 480

describe('the router', () => {
  afterEach(() => {
    Object.assign(window, { scrollY: 0 })
    vi.restoreAllMocks()
  })

  it('renders the shell and, for a signed-in user, the home page at /', async () => {
    renderAt('/', {})
    expect(await screen.findByRole('link', { name: 'StrategySpace' })).toBeInTheDocument()
    expect(screen.getByRole('navigation', { name: 'Pages' })).toBeInTheDocument()
    expect(await screen.findByRole('heading', { level: 1, name: 'Home' })).toBeInTheDocument()
  })

  it('scrolls a page back to where it was left when its address is shown again', async () => {
    const scrolled = vi.spyOn(window, 'scrollTo')
    const { router } = renderAt('/jobs?left=1', {})
    await screen.findByRole('heading', { level: 1, name: 'Jobs' })
    Object.assign(window, { scrollY: LEFT_AT })
    document.dispatchEvent(new Event('scroll'))
    await act(() => router.navigate({ to: '/runs' }))
    await screen.findByRole('heading', { level: 1, name: 'Runs' })
    Object.assign(window, { scrollY: 0 })
    await act(() => router.navigate({ href: '/jobs?left=1' }))
    await waitFor(() => expect(scrolled).toHaveBeenLastCalledWith(expect.objectContaining({ top: LEFT_AT })))
  })
})
