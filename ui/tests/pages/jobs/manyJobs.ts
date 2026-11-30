import type { JobRow } from '../../../src/api/types/runs'
import { json } from '../admin/serve'
import { CLOSE_1540, JOBS_PATH, job, page } from '../runs/fixtures'

export const MANY = 150
const FIRST_PAGE = 100
const SECOND_MS = 1_000

export function pathOf(route: string) {
  return route.slice('GET '.length)
}

export function finishedJobs(count: number): JobRow[] {
  return Array.from({ length: count }, (_, at) =>
    job(`f${at}`, { status: 'done', started_ts: CLOSE_1540 - (at + 1) * SECOND_MS, finished_ts: CLOSE_1540 - at * SECOND_MS }),
  )
}

export function everyJobRoutes(active: JobRow[]) {
  const jobs = [...finishedJobs(MANY - active.length), ...active]
  return {
    [JOBS_PATH]: json(page(jobs.slice(0, FIRST_PAGE), 'more')),
    [`${JOBS_PATH}&cursor=more`]: json(page(jobs.slice(FIRST_PAGE))),
  }
}
