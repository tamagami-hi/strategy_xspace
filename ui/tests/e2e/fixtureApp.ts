import { type ChildProcess, execFileSync, spawn } from 'node:child_process'
import { randomBytes } from 'node:crypto'
import { mkdirSync, rmSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { type APIRequestContext, type Page, expect } from '@playwright/test'
import { ADMIN } from './support'

const repository = fileURLToPath(new URL('../../../', import.meta.url))
const port = Number(process.env.SSP_E2E_PORT ?? 31450) + 5
export const FIXTURE_ORIGIN = `http://127.0.0.1:${port}`
const ARCHIVE = `${repository}tests/fixtures/archive`
const STARTED_WITHIN_MS = 60_000
const STOPPED_WITHIN_MS = 5_000
const SECOND_MS = 1000
const TOO_MANY = 429
const REGISTERED = "select count(*) from jobs where kind = 'registry_check' and status = 'done'"

interface Held {
  app: ChildProcess
  name: string
  data: string
}

const testDatabase = process.env.SSP_TEST_DATABASE_URL ?? ''

function databaseOf(name: string) {
  return `${testDatabase.slice(0, testDatabase.lastIndexOf('/'))}/${name}`
}

function registered({ app, name }: Held) {
  if (app.exitCode !== null) {
    throw new Error(`the app on the fixture archive exited ${app.exitCode}`)
  }
  try {
    const counted = execFileSync('psql', [databaseOf(name), '-Atc', REGISTERED], { stdio: ['ignore', 'pipe', 'ignore'] })
    return counted.toString().trim() !== '0'
  } catch {
    return false
  }
}

async function portFree() {
  try {
    await fetch(`${FIXTURE_ORIGIN}/health`)
    return false
  } catch {
    return true
  }
}

async function waitOut(retryAfter: string | undefined) {
  await new Promise((done) => setTimeout(done, Number(retryAfter ?? 1) * SECOND_MS))
}

export async function startFixtureApp(): Promise<Held> {
  expect(await portFree(), `nothing else serves on ${FIXTURE_ORIGIN}: the other specs use SSP_E2E_PORT + 0, 1 and 2`).toBe(true)
  const name = `ssp_test_${randomBytes(16).toString('hex')}`
  const data = `${repository}target/e2e-data/${name}`
  execFileSync('psql', [testDatabase, '-qc', `create database ${name}`])
  mkdirSync(data, { recursive: true })
  const app = spawn(`${repository}target/debug/ssp-app`, [], {
    stdio: 'ignore',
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
    },
  })
  const held = { app, name, data }
  await expect.poll(() => registered(held), { timeout: STARTED_WITHIN_MS, message: 'the fixture archive is registered' }).toBe(true)
  return held
}

export async function stopFixtureApp(held: Held | undefined) {
  if (held === undefined) {
    return
  }
  const { app, name, data } = held
  if (app.exitCode === null) {
    const exited = new Promise((done) => app.once('exit', done))
    app.kill('SIGTERM')
    const killed = setTimeout(() => app.kill('SIGKILL'), STOPPED_WITHIN_MS)
    await exited
    clearTimeout(killed)
  }
  execFileSync('psql', [testDatabase, '-qc', `drop database if exists ${name} with (force)`])
  rmSync(data, { recursive: true, force: true })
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
