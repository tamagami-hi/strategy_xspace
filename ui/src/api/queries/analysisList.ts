import { useQuery } from '@tanstack/react-query'
import type { AnalysisListItem } from '../types/analysisList'
import { ACTIVE, everyItem } from './runs'

export const analysisListKey = ['analyses', 'list']
const LIST_POLL_MS = 10_000

export function useAnalysisList() {
  return useQuery({
    queryKey: analysisListKey,
    queryFn: () => everyItem<AnalysisListItem>('/api/v1/analyses?limit=500'),
    refetchInterval: (query) =>
      query.state.data?.some((analysis) => ACTIVE.includes(analysis.status)) ? LIST_POLL_MS : false,
  })
}
