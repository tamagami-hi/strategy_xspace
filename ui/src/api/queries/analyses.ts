import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import type { Figure } from '../../charts/PlotlyFigure'
import { getJson, sendJson } from '../client'
import type { AnalysisCreated, AnalysisDetail, AnalysisReport, Comparison, NewAnalysis } from '../types/analyses'
import { useToken } from './admin'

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
  const token = useToken()
  const client = useQueryClient()
  return useMutation({
    mutationFn: async (analysis: NewAnalysis) =>
      sendJson<AnalysisCreated>('POST', '/api/v1/analyses', await token(), analysis),
    onSuccess: (_created, { subject_kind: kind, subject_ids: subjects }) =>
      Promise.all(
        subjects.map((subject) =>
          client.invalidateQueries({ queryKey: [kind === 'sweep' ? 'sweeps' : 'runs', subject], exact: true }),
        ),
      ),
  })
}

export function useCompare(ids: string[], adjustments: Record<string, string>) {
  const token = useToken()
  const chosen = Object.keys(adjustments).length > 0 ? { adjustments } : {}
  return useQuery({
    queryKey: ['compare', ids, adjustments],
    queryFn: async () =>
      sendJson<Comparison>('POST', '/api/v1/runs/compare', await token(), { run_ids: ids, ...chosen }),
    enabled: ids.length > 1,
  })
}
