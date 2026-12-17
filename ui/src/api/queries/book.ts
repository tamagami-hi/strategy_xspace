import { getJson } from '../client'
import type { AlertAsked, BookAlert, ChargesAsked, LegRulesAsked, ManualBook, OrderAsked, OrderFilled } from '../types/book'
import { useSend } from './admin'

const REPLAYS = '/api/v1/replays'

export function usePlaceOrder() {
  return useSend<{ id: string; order: OrderAsked }, OrderFilled>(
    'POST',
    ({ id }) => `${REPLAYS}/${id}/orders`,
    ({ order }) => order,
    [],
  )
}

export function useUndoLeg() {
  return useSend<{ id: string; leg: number }, ManualBook>(
    'DELETE',
    ({ id, leg }) => `${REPLAYS}/${id}/legs/${leg}`,
    () => undefined,
    [],
  )
}

export function useImportBook() {
  return useSend<{ id: string; book: unknown }, ManualBook>(
    'POST',
    ({ id }) => `${REPLAYS}/${id}/book`,
    ({ book }) => book,
    [],
  )
}

export function useBookCharges() {
  return useSend<{ id: string; asked: ChargesAsked }, ManualBook>(
    'PUT',
    ({ id }) => `${REPLAYS}/${id}/book/charges`,
    ({ asked }) => asked,
    [],
  )
}

export function readBookExport(id: string) {
  return getJson<unknown>(`${REPLAYS}/${id}/book?format=json`)
}

export function useAddAlert() {
  return useSend<{ id: string; alert: AlertAsked }, BookAlert>(
    'POST',
    ({ id }) => `${REPLAYS}/${id}/alerts`,
    ({ alert }) => alert,
    [],
  )
}

export function useEditAlert() {
  return useSend<{ id: string; alert: number; asked: AlertAsked }, BookAlert>(
    'PUT',
    ({ id, alert }) => `${REPLAYS}/${id}/alerts/${alert}`,
    ({ asked }) => asked,
    [],
  )
}

export function useRemoveAlert() {
  return useSend<{ id: string; alert: number }, undefined>(
    'DELETE',
    ({ id, alert }) => `${REPLAYS}/${id}/alerts/${alert}`,
    () => undefined,
    [],
  )
}

export function useSetLegRules() {
  return useSend<{ id: string; leg: number; rules: LegRulesAsked }, ManualBook>(
    'PUT',
    ({ id, leg }) => `${REPLAYS}/${id}/legs/${leg}/risk`,
    ({ rules }) => rules,
    [],
  )
}

export function useClearLegRules() {
  return useSend<{ id: string; leg: number }, ManualBook>(
    'DELETE',
    ({ id, leg }) => `${REPLAYS}/${id}/legs/${leg}/risk`,
    () => undefined,
    [],
  )
}
