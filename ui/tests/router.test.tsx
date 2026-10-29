import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { RouterProvider, createMemoryHistory } from '@tanstack/react-router'
import { render, screen } from '@testing-library/react'
import { describe, expect, it, vi } from 'vitest'
import { createAppRouter } from '../src/router'

describe('the router', () => {
  it('renders the shell and the home page at /', async () => {
    vi.stubGlobal(
      'fetch',
      vi.fn(async () => Response.json({ status: 'ok', db: 'ok', version: '0.1.0' })),
    )
    const router = createAppRouter(createMemoryHistory({ initialEntries: ['/'] }))
    const client = new QueryClient({ defaultOptions: { queries: { retry: false } } })
    render(
      <QueryClientProvider client={client}>
        <RouterProvider router={router} />
      </QueryClientProvider>,
    )
    expect(
      await screen.findByRole('heading', { level: 1, name: 'StrategySpace' }),
    ).toBeInTheDocument()
    expect(await screen.findByText('Service: ok')).toBeInTheDocument()
  })
})
