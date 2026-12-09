import { type ChildProcess, execFileSync, spawn } from 'node:child_process'
import { randomBytes } from 'node:crypto'
import { closeSync, mkdirSync, openSync, readFileSync, rmSync } from 'node:fs'
import { createServer } from 'node:net'
import { fileURLToPath } from 'node:url'
import { type APIRequestContext, type Page, expect } from '@playwright/test'
import { ADMIN } from './support'

const repository = fileURLToPath(new URL('../../../', import.meta.url))
const port = Number(process.env.SSP_E2E_PORT ?? 31450) + 5
export const FIXTURE_ORIGIN = `http://127.0.0.1:${port}`
const ARCHIVE = `${repository}tests/fixtures/archive`
const BINARY = `${repository}target/debug/ssp-app`
const LOGS = `${repository}.temp/e2e/fixture-app`
const STARTED_WITHIN_MS = 60_000
export const FIXTURE_HOOK_MS = 90_000
const STOPPED_WITHIN_MS = 5_000
const POLL_MS = 200
const TAIL_LINES = 20
const SECOND_MS = 1000
const TOO_MANY = 429
const REGISTERED = "select count(*) from jobs where kind = 'registry_check' and status = 'done'"

export interface FixtureApp {
  app: ChildProcess
  name: string
  data: string
  log: string
  failed: Error | null
}

export interface FixtureOptions {
  binary?: string
  env?: Record<string, string>
}

const testDatabase = process.env.SSP_TEST_DATABASE_URL ?? ''

function databaseOf(name: string) {
  return `${testDatabase.slice(0, testDatabase.lastIndexOf('/'))}/${name}`
}

function tail(log: string) {
  try {
    return readFileSync(log, 'utf8').trim().split('\n').slice(-TAIL_LINES).join('\n')
  } catch {
    return ''
  }
}

function registeredNow(name: string) {
  try {
    const counted = execFileSync('psql', [databaseOf(name), '-Atc', REGISTERED], { stdio: ['ignore', 'pipe', 'ignore'] })
    return counted.toString().trim() !== '0'
  } catch {
    return false
  }
}

async function untilRegistered(held: FixtureApp) {
  const deadline = Date.now() + STARTED_WITHIN_MS
  for (;;) {
    if (held.failed !== null) {
      throw held.failed
    }
    if (held.app.exitCode !== null) {
      throw new Error(`it exited ${held.app.exitCode}: ${tail(held.log)}`)
    }
    if (registeredNow(held.name)) {
      return
    }
    if (Date.now() > deadline) {
      throw new Error(`the fixture archive was not registered within ${STARTED_WITHIN_MS / SECOND_MS} s: ${tail(held.log)}`)
    }
    await new Promise((done) => setTimeout(done, POLL_MS))
  }
}

export function portFree(): Promise<boolean> {
  return new Promise((done) => {
    const server = createServer()
    server.once('error', () => done(false))
    server.listen(port, '127.0.0.1', () => server.close(() => done(true)))
  })
}

export async function startFixtureApp({ binary = BINARY, env = {} }: FixtureOptions = {}): Promise<FixtureApp> {
  expect(await portFree(), `nothing else serves on ${FIXTURE_ORIGIN}: the other specs use SSP_E2E_PORT + 0, 1 and 2`).toBe(true)
  const name = `ssp_test_${randomBytes(16).toString('hex')}`
  const data = `${repository}target/e2e-data/${name}`
  const log = `${LOGS}/${name}.log`
  mkdirSync(LOGS, { recursive: true })
  execFileSync('psql', [testDatabase, '-qc', `create database ${name}`])
  mkdirSync(data, { recursive: true })
  const out = openSync(log, 'w')
  const app = spawn(binary, [], {
    stdio: ['ignore', out, out],
    env: {
      PATH: process.env.PATH,
      SSP_HTTP_ADDR: `127.0.0.1:${port}`,
      SSP_DATABASE_URL: databaseOf(name),
      SSP_APP_DATA_DIR: data,
      SSP_HOME: repository,
      SSP_ARCHIVE_DIR: ARCHIVE,
      SSP_REQUIRE_ACCESS: 'false',
      SSP_DEV_ACCESS_EMAIL: 'e2e@strategyspace.test',
      SSP_ADMIN_USERNAME: ADMIN.username,
      SSP_ADMIN_PASSWORD: ADMIN.password,
      SSP_LOG: 'warn',
      ...env,
    },
  })
  closeSync(out)
  const held: FixtureApp = { app, name, data, log, failed: null }
  app.on('error', (error) => {
    held.failed = error
  })
  try {
    await untilRegistered(held)
  } catch (error) {
    await stopFixtureApp(held, true)
    throw new Error(`the fixture app on ${name} did not start, its log kept at ${log}: ${error instanceof Error ? error.message : String(error)}`)
  }
  return held
}

export async function stopFixtureApp(held: FixtureApp | undefined, keepLog = false) {
  if (held === undefined) {
    return
  }
  const { app, name, data, log } = held
  if (app.pid !== undefined && app.exitCode === null && app.signalCode === null) {
    const exited = new Promise((done) => app.once('exit', done))
    app.kill('SIGTERM')
    const killed = setTimeout(() => app.kill('SIGKILL'), STOPPED_WITHIN_MS)
    await exited
    clearTimeout(killed)
  }
  execFileSync('psql', [testDatabase, '-qc', `drop database if exists ${name} with (force)`])
  rmSync(data, { recursive: true, force: true })
  if (!keepLog) {
    rmSync(log, { force: true })
  }
}

async function waitOut(retryAfter: string | undefined) {
  await new Promise((done) => setTimeout(done, Number(retryAfter ?? 1) * SECOND_MS))
}

export async function loaded(page: Page, path: string): Promise<void> {
  const reply = await page.goto(path)
  if (reply?.status() === TOO_MANY) {
    await waitOut(reply.headers()['retry-after'])
    return loaded(page, path)
  }
  expect(reply?.ok(), `${path} answered ${reply?.status()}`).toBe(true)
}

export async function signedIn(page: Page): Promise<void> {
  const login = await page.request.post('/api/v1/auth/login', { data: ADMIN })
  if (login.status() === TOO_MANY) {
    await waitOut(login.headers()['retry-after'])
    return signedIn(page)
  }
  expect(login.ok(), await login.text()).toBe(true)
  await loaded(page, '/')
  await expect(page.getByRole('button', { name: `Account: ${ADMIN.username}` })).toBeVisible()
}

export async function read<T>(request: APIRequestContext, path: string): Promise<T> {
  const reply = await request.get(path)
  if (reply.status() === TOO_MANY) {
    await waitOut(reply.headers()['retry-after'])
    return read(request, path)
  }
  expect(reply.status(), path).toBe(200)
  return (await reply.json()) as T
}
