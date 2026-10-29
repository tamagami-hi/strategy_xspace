import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { render, screen } from '@testing-library/react'
import { describe, expect, it, vi } from 'vitest'
import { HomePage } from '../../../src/pages/home/HomePage'

function renderHome() {
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } })
  render(
    <QueryClientProvider client={client}>
      <HomePage />
    </QueryClientProvider>,
  )
}

function serveHealth(health: object) {
  vi.stubGlobal(
    'fetch',
    vi.fn(async () => Response.json(health)),
  )
}

describe('HomePage', () => {
  it('shows a healthy service and database with the version', async () => {
    serveHealth({ status: 'ok', db: 'ok', version: '0.1.0' })
    renderHome()
    expect(await screen.findByText('Service: ok')).toBeInTheDocument()
    expect(screen.getByText('Database: ok')).toBeInTheDocument()
    expect(screen.getByText('Version 0.1.0')).toBeInTheDocument()
  })

  it('shows an unconfigured service and database as they are', async () => {
    serveHealth({ status: 'unconfigured', db: 'unconfigured', version: '0.1.0' })
    renderHome()
    expect(await screen.findByText('Service: unconfigured')).toBeInTheDocument()
    expect(screen.getByText('Database: unconfigured')).toBeInTheDocument()
  })

  it('says the service is unreachable when the request fails', async () => {
    vi.stubGlobal(
      'fetch',
      vi.fn(async () => {
        throw new TypeError('Failed to fetch')
      }),
    )
    renderHome()
    expect(await screen.findByText('Service unreachable')).toBeInTheDocument()
  })
})
