import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import type { Figure } from '../../charts/PlotlyFigure'
import { getJson, sendJson } from '../client'
import type { AnalysisCreated, AnalysisDetail, AnalysisReport, Comparison, NewAnalysis } from '../types/analyses'
import { useMe } from './admin'

const ANALYSIS_POLL_MS = 2_000
const UNFINISHED = ['queued', 'claimed', 'running']

export function useAnalysis(id: string) {
  return useQuery({
    queryKey: ['analyses', id],
    queryFn: () => getJson<AnalysisDetail>(`/api/v1/analyses/${id}`),
    refetchInterval: (query) => (UNFINISHED.includes(query.state.data?.status ?? '') ? ANALYSIS_POLL_MS : false),
  })
}

export function useReport(id: string) {
  return useQuery({
    queryKey: ['analyses', id, 'report'],
    queryFn: () => getJson<AnalysisReport>(`/api/v1/analyses/${id}/report`),
  })
}

export function useFigure(id: string, name: string) {
  return useQuery({
    queryKey: ['analyses', id, 'figures', name],
    queryFn: () => getJson<Figure>(`/api/v1/analyses/${id}/figures/${name}`),
  })
}

export function useRequestAnalysis() {
  const me = useMe()
  const client = useQueryClient()
  return useMutation({
    mutationFn: (analysis: NewAnalysis) =>
      sendJson<AnalysisCreated>('POST', '/api/v1/analyses', me.data?.csrf_token ?? '', analysis),
    onSuccess: (_created, analysis) =>
      Promise.all(
        analysis.subject_ids.map((subject) => client.invalidateQueries({ queryKey: ['runs', subject], exact: true })),
      ),
  })
}

export function useCompare(ids: string[], adjustments: Record<string, string>) {
  const me = useMe()
  const chosen = Object.keys(adjustments).length > 0 ? { adjustments } : {}
  return useQuery({
    queryKey: ['compare', ids, adjustments],
    queryFn: () =>
      sendJson<Comparison>('POST', '/api/v1/runs/compare', me.data?.csrf_token ?? '', { run_ids: ids, ...chosen }),
    enabled: ids.length > 1 && me.data !== undefined,
  })
}
