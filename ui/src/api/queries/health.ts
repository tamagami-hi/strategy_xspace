import { useQuery } from '@tanstack/react-query'
import { getJson } from '../client'
import type { Health } from '../types'

export function useHealth() {
  return useQuery({
    queryKey: ['health'],
    queryFn: () => getJson<Health>('/health'),
  })
}
