import type { AnalysisListItem } from '../../api/types/analysisList'
import type { RunSummary } from '../../api/types/runs'
import type { StrategyRow } from '../../api/types/strategies'
import type { Sweep } from '../../api/types/sweeps'
import { kindTitle } from '../analyses/kindNames'
import { menuFor } from './menu'

export interface Found {
  key: string
  name: string
  detail: string
  href: string
}

export interface Named {
  runs: readonly RunSummary[]
  sweeps: readonly Pick<Sweep, 'id' | 'strategy' | 'run_fields'>[]
  strategies: readonly Pick<StrategyRow, 'id' | 'name'>[]
  analyses: readonly Pick<AnalysisListItem, 'id' | 'kind' | 'subject_kind' | 'subjects'>[]
}

const MOST = 40

function sweepName(sweep: Pick<Sweep, 'strategy' | 'run_fields'>) {
  return sweep.run_fields?.name || `Sweep of ${sweep.strategy.name}, version ${sweep.strategy.version}`
}

function pages(admin: boolean): Found[] {
  return menuFor(admin).flatMap(({ group, items }) =>
    items.map((item) => ({ key: `page ${item.to}`, name: item.name, detail: group, href: item.to })),
  )
}

function subjectsOf({ subject_kind: kind, subjects }: Named['analyses'][number]) {
  const removed = kind === 'sweep' ? 'a sweep since removed' : 'a run since removed'
  return subjects.map((subject) => subject.name ?? removed).join(' and ')
}

function results({ runs, sweeps, strategies, analyses }: Named): Found[] {
  return [
    ...runs.map((run) => ({
      key: `run ${run.id}`,
      name: run.name,
      detail: `Run of ${run.strategy.name}, version ${run.strategy.version}`,
      href: `/runs/${run.id}`,
    })),
    ...sweeps.map((sweep) => ({
      key: `sweep ${sweep.id}`,
      name: sweepName(sweep),
      detail: sweep.run_fields?.name ? `Sweep of ${sweep.strategy.name}, version ${sweep.strategy.version}` : 'Sweep',
      href: `/sweeps/${sweep.id}`,
    })),
    ...strategies.map((strategy) => ({
      key: `strategy ${strategy.id}`,
      name: strategy.name,
      detail: 'Strategy',
      href: `/strategies/${strategy.id}`,
    })),
    ...analyses.map((analysis) => ({
      key: `analysis ${analysis.id}`,
      name: kindTitle(analysis.kind),
      detail: `Analysis of ${subjectsOf(analysis)}`,
      href: `/analyses/${analysis.id}`,
    })),
  ]
}

export function searchItems(query: string, admin: boolean, named: Named): Found[] {
  const words = query.toLowerCase().split(/\s+/).filter(Boolean)
  if (words.length === 0) {
    return pages(admin)
  }
  return [...pages(admin), ...results(named)]
    .filter((found) => {
      const text = `${found.name} ${found.detail}`.toLowerCase()
      return words.every((word) => text.includes(word))
    })
    .slice(0, MOST)
}
