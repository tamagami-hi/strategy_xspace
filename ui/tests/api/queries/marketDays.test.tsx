import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { renderHook, waitFor } from '@testing-library/react'
import type { ReactNode } from 'react'
import { describe, expect, it } from 'vitest'
import { marketDaysKey, useIndexDays, useMarketDays } from '../../../src/api/queries/market'
import { json, serve } from '../../pages/admin/serve'

const DAY = { date: '2026-10-19', in_store: false, seconds: null, expiry: '2026-10-20', schema_version: 2, axis_trusted: true }

function clientAndWrapper() {
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } })
  const wrapper = ({ children }: { children: ReactNode }) => <QueryClientProvider client={client}>{children}</QueryClientProvider>
  return { client, wrapper }
}

describe("one read of a source's archived days, for every reader", () => {
  it('serves an index by its name and by its source from one cache entry, read once', async () => {
    const sent = serve({ 'GET /api/v1/market/days?source=index:NIFTY': json({ days: [DAY] }) })
    const { client, wrapper } = clientAndWrapper()
    const { result } = renderHook(() => ({ index: useIndexDays('NIFTY'), source: useMarketDays('index:NIFTY') }), { wrapper })
    await waitFor(() => expect(result.current.source.data).toEqual({ days: [DAY] }))
    expect(result.current.index.data).toBe(result.current.source.data)
    expect(sent.map((each) => each.path)).toEqual(['/api/v1/market/days?source=index:NIFTY'])
    expect(client.getQueryData(marketDaysKey('index:NIFTY'))).toEqual({ days: [DAY] })
  })

  it("encodes the underlying's name in the address, never the source's kind, and keys the cache by the source as given", async () => {
    const sent = serve({ 'GET /api/v1/market/days?source=index:M%26M%20ONE': json({ days: [] }) })
    const { client, wrapper } = clientAndWrapper()
    const { result } = renderHook(() => useIndexDays('M&M ONE'), { wrapper })
    await waitFor(() => expect(result.current.data).toEqual({ days: [] }))
    expect(sent.map((each) => each.path)).toEqual(['/api/v1/market/days?source=index:M%26M%20ONE'])
    expect(marketDaysKey('index:M&M ONE')).toEqual(['market', 'days', 'index:M&M ONE'])
    expect(client.getQueryData(['market', 'days', 'index:M&M ONE'])).toEqual({ days: [] })
  })

  it('reads a matrix source as it is spelled, and nothing for no source', async () => {
    const sent = serve({ 'GET /api/v1/market/days?source=stocks': json({ days: [DAY] }) })
    const { wrapper } = clientAndWrapper()
    const { result } = renderHook(() => ({ stocks: useMarketDays('stocks'), none: useMarketDays(null) }), { wrapper })
    await waitFor(() => expect(result.current.stocks.data).toEqual({ days: [DAY] }))
    expect(result.current.none.fetchStatus).toBe('idle')
    expect(sent.map((each) => each.path)).toEqual(['/api/v1/market/days?source=stocks'])
  })
})
