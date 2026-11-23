import type { AnalysisListItem } from '../../api/types/analysisList'

export const REMOVED = { run: 'a run since removed', sweep: 'a sweep since removed', analysis: 'an analysis since removed' }

export function subjectNames({ subject_kind: kind, subjects }: Pick<AnalysisListItem, 'subject_kind' | 'subjects'>) {
  return subjects.map((subject) => subject.name ?? (kind === 'sweep' ? REMOVED.sweep : REMOVED.run)).join(' and ')
}
