import { type QueryClient, useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { getJson, sendJson } from '../client'
import type { Identity, LoginReply, MarketStatus } from '../types'
import { meKey, useToken } from './admin'
import { forgetKept, keptFor, signingOut } from '../../pages/shell/kept'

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
    mutationFn: async (credentials: Credentials) => sendJson<LoginReply>('POST', '/api/v1/auth/login', '', credentials),
    onSuccess: async (reply) => {
      keptFor(reply.user.id)
      forgetTheLastUser(client)
      await client.invalidateQueries({ queryKey: meKey })
    },
  })
}

export function useLogout() {
  const client = useQueryClient()
  const token = useToken()
  return useMutation({
    mutationFn: async () => {
      const csrf = await token()
      await signingOut(csrf)
      return sendJson<void>('POST', '/api/v1/auth/logout', csrf)
    },
    onSuccess: async () => {
      forgetTheLastUser(client)
      forgetKept()
      await client.resetQueries({ queryKey: meKey })
    },
  })
}

export function useChangePassword() {
  const client = useQueryClient()
  const token = useToken()
  return useMutation({
    mutationFn: async (change: PasswordChange) =>
      sendJson<void>('POST', '/api/v1/auth/change-password', await token(), change),
    onSuccess: () => client.invalidateQueries({ queryKey: meKey }),
  })
}
