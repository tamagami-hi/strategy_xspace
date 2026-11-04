import { type QueryClient, useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { getJson, sendJson } from '../client'
import type { Identity, LoginReply, MarketStatus } from '../types'
import { meKey, useMe } from './admin'

export const identityKey = ['auth', 'identity']
export const marketStatusKey = ['market', 'status']
const MINUTE = 60_000

export interface Credentials {
  username: string
  password: string
}

export interface PasswordChange {
  current_password: string
  new_password: string
}

function forgetTheLastUser(client: QueryClient) {
  client.removeQueries({ predicate: (query) => query.queryKey[0] !== 'auth' })
}

export function useIdentity() {
  return useQuery({ queryKey: identityKey, queryFn: () => getJson<Identity>('/api/v1/auth/identity') })
}

export function useMarketStatus(enabled: boolean) {
  return useQuery({
    queryKey: marketStatusKey,
    queryFn: () => getJson<MarketStatus>('/api/v1/market/status'),
    refetchInterval: MINUTE,
    enabled,
  })
}

export function useLogin() {
  const client = useQueryClient()
  return useMutation({
    mutationFn: (credentials: Credentials) => sendJson<LoginReply>('POST', '/api/v1/auth/login', '', credentials),
    onSuccess: async () => {
      forgetTheLastUser(client)
      await client.invalidateQueries({ queryKey: meKey })
    },
  })
}

export function useLogout() {
  const client = useQueryClient()
  const me = useMe()
  return useMutation({
    mutationFn: () => sendJson<void>('POST', '/api/v1/auth/logout', me.data?.csrf_token ?? ''),
    onSuccess: async () => {
      forgetTheLastUser(client)
      await client.resetQueries({ queryKey: meKey })
    },
  })
}

export function useChangePassword() {
  const client = useQueryClient()
  const me = useMe()
  return useMutation({
    mutationFn: (change: PasswordChange) =>
      sendJson<void>('POST', '/api/v1/auth/change-password', me.data?.csrf_token ?? '', change),
    onSuccess: () => client.invalidateQueries({ queryKey: meKey }),
  })
}
