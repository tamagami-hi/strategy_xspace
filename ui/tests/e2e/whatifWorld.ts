import { execFileSync } from 'node:child_process'
import { mkdirSync, rmSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { type FixtureApp, startFixtureApp, stopFixtureApp } from './fixtureApp'

const repository = fileURLToPath(new URL('../../../', import.meta.url))
const FOLDER = `${repository}target/e2e-data/whatif-${process.env.SSP_E2E_PORT ?? 31450}`
export const WORLD_HOOK_MS = 900_000

interface MadeDay {
  day: string
  expiry: string
  holidays: string[]
}

export interface WhatIfWorld extends MadeDay {
  held: FixtureApp
}

function entered({ day, holidays }: MadeDay) {
  const by = "(select id from users where role = 'admin' limit 1)"
  return [
    `insert into risk_free_rates (effective_from, rate_ppb, entered_at, source) values ('2020-01-01', 60000000, now(), 'rbi_import')`,
    `insert into market_events (date, kind, description, source, entered_by, entered_at) values ('${day}', 'budget', 'a made-up budget', 'a test', ${by}, now())`,
    ...holidays.map(
      (date) => `insert into exchange_holidays (date, exchange, description, source, entered_by, entered_at) values ('${date}', 'NSE', 'made up', 'a test', ${by}, now())`,
    ),
  ].join(';')
}

function madeDay(): MadeDay {
  rmSync(FOLDER, { recursive: true, force: true })
  mkdirSync(`${FOLDER}/tmp`, { recursive: true })
  const build = ['run', '--locked', '--quiet', '-p', 'ssp-app', '--example', 'whatif_day', '--', `${FOLDER}/day`]
  const told = execFileSync('cargo', build, { cwd: repository, env: { ...process.env, TMPDIR: `${FOLDER}/tmp` }, stdio: ['ignore', 'pipe', 'inherit'] })
  return JSON.parse(told.toString()) as MadeDay
}

export async function startWhatIfWorld(): Promise<WhatIfWorld> {
  const made = madeDay()
  const env = { SSP_ARCHIVE_DIR: `${FOLDER}/day/archive`, SSP_CANDLES_DIR: `${FOLDER}/day/candles`, SSP_WHATIF_DIR: `${FOLDER}/day/whatif` }
  const held = await startFixtureApp({ env })
  const testDatabase = process.env.SSP_TEST_DATABASE_URL ?? ''
  const database = `${testDatabase.slice(0, testDatabase.lastIndexOf('/'))}/${held.name}`
  execFileSync('psql', [database, '-qv', 'ON_ERROR_STOP=1', '-c', entered(made)])
  return { ...made, held }
}

export async function stopWhatIfWorld(world: WhatIfWorld | undefined) {
  await stopFixtureApp(world?.held)
  rmSync(FOLDER, { recursive: true, force: true })
}
