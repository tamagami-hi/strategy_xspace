import { Link } from '@tanstack/react-router'
import { useEffect, useState } from 'react'
import { useAnalysisList } from '../../api/queries/analysisList'
import { ACTIVE, useRunList } from '../../api/queries/runs'
import { useSweepList } from '../../api/queries/sweeps'
import type { AnalysisListItem } from '../../api/types/analysisList'
import type { JobRow, RunSummary } from '../../api/types/runs'
import type { Sweep } from '../../api/types/sweeps'
import { REMOVED, subjectNames } from '../analyses/subjectNames'
import { sweepName } from '../sweeps/sweepName'

type Subject = keyof typeof REMOVED

const UNTITLED = 'Analysis'

export interface JobNames {
  of: ReadonlyMap<string, string>
  isGone: (id: string, subject: Subject) => boolean
  settled: boolean
}

type NamedAnalysis = Pick<AnalysisListItem, 'id' | 'subject_kind' | 'subjects'>

interface Lists {
  runs: RunSummary[] | undefined
  sweeps: Sweep[] | undefined
  analyses: NamedAnalysis[] | undefined
}

function analysesOf(jobs: readonly JobRow[]): NamedAnalysis[] {
  return jobs.flatMap(({ target, analysis }) => (target.analysis_id && analysis ? [{ id: target.analysis_id, ...analysis }] : []))
}

function removedAnalyses(jobs: readonly JobRow[]): ReadonlySet<string> {
  return new Set(jobs.flatMap(({ target, analysis }) => (target.analysis_id && analysis === null ? [target.analysis_id] : [])))
}

function namesOf({ runs, sweeps, analyses }: Lists): ReadonlyMap<string, string> {
  return new Map([
    ...(runs ?? []).map((run) => [run.id, run.name] as const),
    ...(sweeps ?? []).map((sweep) => [sweep.id, sweepName(sweep)] as const),
    ...(analyses ?? []).map((analysis) => [analysis.id, subjectNames(analysis)] as const),
  ])
}

export function jobNames(lists: Lists): JobNames {
  const read = { run: lists.runs, sweep: lists.sweeps, analysis: lists.analyses }
  return { of: namesOf(lists), isGone: (_, subject) => read[subject] !== undefined, settled: true }
}

export function namesFromJobs(lists: Omit<Lists, 'analyses'>, jobs: readonly JobRow[] | undefined): JobNames {
  const listed = jobNames({ ...lists, analyses: jobs && analysesOf(jobs) })
  const removed = removedAnalyses(jobs ?? [])
  return {
    of: listed.of,
    isGone: (id, subject) => (subject === 'analysis' ? removed.has(id) : listed.isGone(id, subject)),
    settled: true,
  }
}

export function subjectOf({ target }: JobRow): readonly [id: string, subject: Subject] | null {
  const found = [
    [target.run_id, 'run'],
    [target.sweep_id, 'sweep'],
    [target.analysis_id, 'analysis'],
  ] as const
  const [id, subject] = found.find(([each]) => each) ?? []
  return id && subject ? [id, subject] : null
}

export function useJobNames(jobs: readonly JobRow[]): JobNames {
  const lists = [useRunList(), useSweepList(), useAnalysisList()] as const
  const [runs, sweeps, analyses] = lists
  const [asked, setAsked] = useState<ReadonlyMap<string, boolean>>(new Map())
  const of = namesOf({ runs: runs.data, sweeps: sweeps.data, analyses: analyses.data })
  const unasked = jobs.flatMap((job) => {
    const id = subjectOf(job)?.[0]
    return id === undefined || of.has(id) || asked.has(id) ? [] : [id]
  })
  const key = unasked.join(' ')
  const reading = lists.some((list) => list.isFetching)
  useEffect(() => {
    if (key === '' || reading) {
      return
    }
    void Promise.all([runs.refetch(), sweeps.refetch(), analyses.refetch()]).then((read) => {
      const whole = read.every((list) => list.isSuccess)
      setAsked((held) => new Map([...held, ...key.split(' ').map((id) => [id, whole] as const)]))
    })
  }, [key, reading])
  const settled = unasked.length === 0 && !lists.some((list) => list.isPending)
  return { of, isGone: (id) => asked.get(id) === true, settled }
}

function removedText(job: JobRow, { isGone }: JobNames) {
  const found = subjectOf(job)
  return found && !ACTIVE.includes(job.status) && isGone(found[0], found[1]) ? REMOVED[found[1]] : null
}

function Unnamed({ job }: { job: JobRow }) {
  const { run_id: run, sweep_id: sweep, analysis_id: analysis } = job.target
  if (run) {
    return (
      <Link to="/runs/$id" params={{ id: run }}>
        {job.status === 'done' ? 'Results' : 'The run'}
      </Link>
    )
  }
  if (sweep) {
    return (
      <Link to="/sweeps/$id" params={{ id: sweep }}>
        The sweep
      </Link>
    )
  }
  return analysis ? (
    <Link to="/analyses/$id" params={{ id: analysis }}>
      The analysis
    </Link>
  ) : null
}

export function jobTitle(job: JobRow): string {
  return job.analysis?.title ?? UNTITLED
}

export function JobSubject({ job, names }: { job: JobRow; names: JobNames }) {
  const { run_id: run, sweep_id: sweep, analysis_id: analysis } = job.target
  const name = [run, sweep, analysis].map((id) => id && names.of.get(id)).find(Boolean)
  if (run && name) {
    return (
      <Link to="/runs/$id" params={{ id: run }}>
        {name}
      </Link>
    )
  }
  if (sweep && name) {
    return (
      <Link to="/sweeps/$id" params={{ id: sweep }}>
        {name}
      </Link>
    )
  }
  if (analysis && name) {
    return (
      <Link to="/analyses/$id" params={{ id: analysis }}>
        {jobTitle(job)} of {name}
      </Link>
    )
  }
  return removedText(job, names) ?? <Unnamed job={job} />
}
