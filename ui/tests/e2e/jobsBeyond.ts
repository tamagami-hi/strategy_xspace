import { execFileSync } from 'node:child_process'
import { type Page, expect } from '@playwright/test'
import { serverDatabase } from './serverDatabase'
import { ADMIN, patiently } from './support'

const OLD_DONE_JOBS = `insert into jobs (id, owner_id, kind, target, status, created_at, started_at, finished_at)
  select gen_random_uuid(), u.id, 'builder_run', jsonb_build_object('run_id', gen_random_uuid()), 'done',
         now() - interval '1 day' - n * interval '1 minute',
         now() - interval '1 day' - n * interval '1 minute',
         now() - interval '1 day' - n * interval '1 minute' + interval '10 seconds'
  from users u, generate_series(1, :'missing'::int) n
  where u.username = :'owner'`

async function jobsHeld(page: Page) {
  const listed = await patiently(() => page.request.get('/api/v1/jobs?limit=1'))
  expect(listed.status()).toBe(200)
  return ((await listed.json()) as { total: number }).total
}

export async function jobsBeyond(page: Page, count: number) {
  const missing = count + 1 - (await jobsHeld(page))
  if (missing > 0) {
    execFileSync('psql', [serverDatabase(), '-qv', `missing=${missing}`, '-v', `owner=${ADMIN.username}`], {
      input: OLD_DONE_JOBS,
    })
  }
  expect(await jobsHeld(page)).toBeGreaterThan(count)
}
