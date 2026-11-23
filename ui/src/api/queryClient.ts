import { QueryClient } from '@tanstack/react-query'
import { mayRetry } from './client'

export const READ_FRESH_MS = 5_000

export function appQueryClient(): QueryClient {
  return new QueryClient({ defaultOptions: { queries: { retry: mayRetry, staleTime: READ_FRESH_MS } } })
}
