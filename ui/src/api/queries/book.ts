import { getJson } from '../client'
import type { ManualBook, OrderAsked, OrderFilled } from '../types/book'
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

export function useImportBook() {
  return useSend<{ id: string; book: unknown }, ManualBook>(
    'POST',
    ({ id }) => `${REPLAYS}/${id}/book`,
    ({ book }) => book,
    [],
  )
}

export function readBookExport(id: string) {
  return getJson<unknown>(`${REPLAYS}/${id}/book?format=json`)
}
