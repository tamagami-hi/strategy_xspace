import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { type Change, getJson, sendJson } from '../client'
import type { Account, HolidayRow, Items, Me, Page, PlanRow, RateRow } from '../types'
export const meKey = ['auth', 'me']
export const usersKey = ['admin', 'users']
export const ratesKey = ['admin', 'rates']
export const holidaysKey = ['admin', 'holidays']
export const plansKey = ['admin', 'plans']
export function useMe() {
  return useQuery({ queryKey: meKey, queryFn: () => getJson<Me>('/api/v1/auth/me') })
}
export function useAccounts() {
  return useQuery({ queryKey: usersKey, queryFn: () => getJson<Page<Account>>('/api/v1/admin/users?limit=500') })
}
export function useRates() {
  return useQuery({ queryKey: ratesKey, queryFn: () => getJson<Items<RateRow>>('/api/v1/admin/risk-free-rates') })
}
export function useHolidays() {
  return useQuery({ queryKey: holidaysKey, queryFn: () => getJson<Items<HolidayRow>>('/api/v1/admin/holidays') })
}
export function usePlans() {
  return useQuery({ queryKey: plansKey, queryFn: () => getJson<Items<PlanRow>>('/api/v1/admin/brokerage-plans') })
}
export function useSend<Input, Output>(
  method: Change,
  path: (input: Input) => string,
  body: (input: Input) => unknown,
  refresh: string[][],
) {
  const client = useQueryClient()
  const me = useMe()
  return useMutation({
    mutationFn: (input: Input) => sendJson<Output>(method, path(input), me.data?.csrf_token ?? '', body(input)),
    onSuccess: () => Promise.all(refresh.map((queryKey) => client.invalidateQueries({ queryKey }))),
  })
}
