import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import type { Figure } from '../../charts/PlotlyFigure'
import { ApiError, getJson, sendJson } from '../client'
import { isGone } from '../gone'
import { paced } from '../paced'
import type {
  AnalysisCreated,
  AnalysisDetail,
  AnalysisReport,
  AnalysisTable,
  Comparison,
  NewAnalysis,
} from '../types/analyses'
import { useToken } from './admin'

const ANALYSIS_POLL_MS = 2_000
const UNFINISHED = ['queued', 'claimed', 'running']
const FIRST_SERVER_ERROR = 500
const TOO_MANY_REQUESTS = 429

function mayPass(error: Error | null) {
  if (error instanceof ApiError) {
    return error.status >= FIRST_SERVER_ERROR || error.status === TOO_MANY_REQUESTS
  }
  return error !== null
}

export function analysisPollMs({ data, error }: { data: AnalysisDetail | undefined; error: Error | null }) {
  const reading = data === undefined ? mayPass(error) : UNFINISHED.includes(data.status) && !isGone(error)
  return reading ? ANALYSIS_POLL_MS : false
}

export function useAnalysis(id: string, enabled = true) {
  return useQuery({
    queryKey: ['analyses', id],
    queryFn: () => getJson<AnalysisDetail>(`/api/v1/analyses/${id}`),
    refetchInterval: (query) => analysisPollMs(query.state),
    enabled,
  })
}

export function useReport(id: string, enabled = true) {
  return useQuery({
    queryKey: ['analyses', id, 'report'],
    queryFn: () => getJson<AnalysisReport>(`/api/v1/analyses/${id}/report`),
    enabled,
  })
}

export function useFigure(id: string, name: string) {
  return useQuery({
    queryKey: ['analyses', id, 'figures', name],
    queryFn: () => paced(() => getJson<Figure>(`/api/v1/analyses/${id}/figures/${name}`)),
  })
}

export function useTable(id: string, name: string, enabled = true) {
  return useQuery({
    queryKey: ['analyses', id, 'tables', name],
    queryFn: () => getJson<AnalysisTable>(`/api/v1/analyses/${id}/tables/${name}`),
    enabled,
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

export function useCompare(ids: string[], adjustments: Record<string, string>, ready: boolean) {
  const token = useToken()
  const chosen = Object.keys(adjustments).length > 0 ? { adjustments } : {}
  return useQuery({
    queryKey: ['compare', ids, adjustments],
    queryFn: async () =>
      sendJson<Comparison>('POST', '/api/v1/runs/compare', await token(), { run_ids: ids, ...chosen }),
    enabled: ids.length > 1 && ready,
  })
}
