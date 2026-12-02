import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { ApiError, getJson, sendJson } from '../client'
import type { Items } from '../types'
import type { DirectoryUser, Given, Notices } from '../types/sharing'
import { usePages, useSend, useToken } from './admin'

export const directoryKey = ['users', 'directory']
export const noticesKey = ['notifications']
export const givenKey = ['shares', 'given']
export const adminSharesKey = ['admin', 'shares']
export const NOTICES_SHOWN = 20
const SHARES_PAGE = 100
export const SHARES_NOUN = 'shares and copies'
const NOTICE_POLL_MS = 60_000

export function useDirectory(enabled = true) {
  return useQuery({
    queryKey: directoryKey,
    queryFn: () => getJson<Items<DirectoryUser>>('/api/v1/users/directory'),
    enabled,
  })
}

function unreadOnly(unread: number): Notices {
  return { items: [], next_cursor: null, total: null, unread_count: unread }
}

export function useNotices(unreadAtSignIn: number) {
  return useQuery({
    queryKey: noticesKey,
    queryFn: () => getJson<Notices>(`/api/v1/notifications?limit=${NOTICES_SHOWN}`),
    initialData: () => unreadOnly(unreadAtSignIn),
    initialDataUpdatedAt: () => Date.now(),
    staleTime: NOTICE_POLL_MS,
    refetchInterval: NOTICE_POLL_MS,
  })
}

export function useMarkRead() {
  return useSend<string, void>('POST', (id) => `/api/v1/notifications/${id}/read`, () => undefined, [noticesKey])
}

export function useMarkAllRead() {
  return useSend<undefined, void>('POST', () => '/api/v1/notifications/read_all', () => undefined, [noticesKey])
}

export function useGiven() {
  return usePages<Given>(givenKey, `/api/v1/shares/given?limit=${SHARES_PAGE}`)
}

export function useAdminShares(user: string) {
  const filter = user === '' ? '' : `&user=${user}`
  return usePages<Given>([...adminSharesKey, user], `/api/v1/admin/shares?limit=${SHARES_PAGE}${filter}`, undefined, true)
}

export function useStopShare(admin: boolean) {
  return useSend<{ run: string; receiver: string }, void>(
    'DELETE',
    ({ run, receiver }) => (admin ? `/api/v1/admin/shares/${run}/${receiver}` : `/api/v1/runs/${run}/shares/${receiver}`),
    () => undefined,
    [givenKey, adminSharesKey, ['runs']],
  )
}

export interface Outcome {
  username: string
  said: string
  refused: boolean
}

export function stillChosen(outcomes: readonly Outcome[]) {
  return outcomes.filter((outcome) => outcome.refused).map((outcome) => outcome.username)
}

function refusal(error: unknown) {
  if (error instanceof ApiError && error.status === 404) {
    return 'no active account has that username'
  }
  return error instanceof Error ? error.message : 'refused'
}

export interface ToEach {
  path: string
  usernames: readonly string[]
  body: (username: string) => unknown
  done: (username: string) => string
}

export function useSendToEach(refresh: readonly string[][]) {
  const client = useQueryClient()
  const token = useToken()
  return useMutation({
    mutationFn: async ({ path, usernames, body, done }: ToEach): Promise<Outcome[]> => {
      const csrf = await token()
      const outcomes: Outcome[] = []
      for (const username of usernames) {
        try {
          await sendJson<unknown>('POST', path, csrf, body(username))
          outcomes.push({ username, said: done(username), refused: false })
        } catch (error) {
          outcomes.push({ username, said: `${username}: ${refusal(error)}`, refused: true })
        }
      }
      return outcomes
    },
    onSettled: () => Promise.all(refresh.map((queryKey) => client.invalidateQueries({ queryKey }))),
  })
}
