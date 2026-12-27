import { execFileSync } from 'node:child_process'
import { readFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'

const repository = fileURLToPath(new URL('../../../', import.meta.url))
const port = Number(process.env.SSP_E2E_PORT ?? 31450)
const testDatabase = process.env.SSP_TEST_DATABASE_URL ?? ''

export function serverDatabase() {
  const name = readFileSync(`${repository}target/e2e-data/${port}.database`, 'utf8').trim()
  return `${testDatabase.slice(0, testDatabase.lastIndexOf('/'))}/${name}`
}

export function noRateIsEntered() {
  execFileSync('psql', [serverDatabase(), '-qv', 'ON_ERROR_STOP=1', '-c', 'delete from risk_free_rates'])
}
