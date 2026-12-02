import type { CoveredDay, DayLot, LotDownload } from '../types/lotDays'
import { usePages } from './admin'

export const lotDaysKey = ['admin', 'lot-days']
const LIST_ROWS = '500'
const DOWNLOAD_ROWS = '100'

export function dayLotsPath(day: string, disagreeing: boolean) {
  const asked = new URLSearchParams({ limit: LIST_ROWS })
  if (disagreeing) {
    asked.set('disagreeing', 'true')
  }
  return `/api/v1/admin/lot-days/${day}?${asked}`
}

export function useCoverage() {
  return usePages<CoveredDay>([...lotDaysKey, 'coverage'], `/api/v1/admin/lot-days?limit=${LIST_ROWS}`)
}

export function useDayLots(day: string, disagreeing: boolean) {
  return usePages<DayLot>([...lotDaysKey, 'day', day, disagreeing], dayLotsPath(day, disagreeing), undefined, true)
}

export function useDownloads() {
  return usePages<LotDownload>(
    [...lotDaysKey, 'downloads'],
    `/api/v1/admin/lot-days/downloads?limit=${DOWNLOAD_ROWS}`,
  )
}
