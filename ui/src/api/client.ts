import type { ErrorEnvelope, Problem } from './types'

export class ApiError extends Error {
  readonly status: number
  readonly code: string | null
  readonly details: Problem[]

  constructor(status: number, code: string | null, message: string, details: Problem[] = []) {
    super(message)
    this.name = 'ApiError'
    this.status = status
    this.code = code
    this.details = details
  }
}

function isEnvelope(body: unknown): body is ErrorEnvelope {
  if (typeof body !== 'object' || body === null || !('error' in body)) {
    return false
  }
  const { error } = body
  return typeof error === 'object' && error !== null && 'code' in error && typeof error.code === 'string'
}

async function errorFrom(response: Response): Promise<ApiError> {
  const fallback = `${response.status} ${response.statusText}`.trim()
  const body: unknown = await response.json().catch(() => null)
  if (isEnvelope(body)) {
    const { code, message, details } = body.error
    return new ApiError(response.status, code, message || fallback, details ?? [])
  }
  return new ApiError(response.status, null, fallback)
}

const FIRST_SERVER_ERROR = 500
const TOO_MANY_REQUESTS = 429
const READS_RETRIED = 2
const WRITES_RESENT = 2
const LONGEST_WAIT_SECONDS = 2
const MS_PER_SECOND = 1000

export function mayRetry(failures: number, error: Error) {
  const passing = !(error instanceof ApiError) || error.status >= FIRST_SERVER_ERROR || error.status === TOO_MANY_REQUESTS
  return passing && failures < READS_RETRIED
}

export async function getJson<T>(path: string): Promise<T> {
  const response = await fetch(path, {
    credentials: 'same-origin',
    headers: { Accept: 'application/json' },
  })
  if (!response.ok) {
    throw await errorFrom(response)
  }
  return (await response.json()) as T
}

function waitBeforeResending(response: Response) {
  if (response.status !== TOO_MANY_REQUESTS) {
    return null
  }
  const seconds = Number(response.headers.get('Retry-After'))
  return Number.isFinite(seconds) && seconds >= 0 && seconds <= LONGEST_WAIT_SECONDS ? seconds * MS_PER_SECOND : null
}

async function sent(send: () => Promise<Response>) {
  let response = await send()
  for (let resent = 0; resent < WRITES_RESENT; resent += 1) {
    const wait = waitBeforeResending(response)
    if (wait === null) {
      return response
    }
    await new Promise((resolve) => setTimeout(resolve, wait))
    response = await send()
  }
  return response
}

async function answer<T>(response: Response): Promise<T> {
  if (!response.ok) {
    throw await errorFrom(response)
  }
  return (response.status === 204 ? undefined : await response.json()) as T
}

export type Change = 'POST' | 'PUT' | 'PATCH' | 'DELETE'
export async function sendJson<T>(method: Change, path: string, csrf: string, body?: unknown): Promise<T> {
  const response = await sent(() =>
    fetch(path, {
      method,
      credentials: 'same-origin',
      headers: { Accept: 'application/json', 'Content-Type': 'application/json', 'X-SSP-CSRF': csrf },
      body: body === undefined ? undefined : JSON.stringify(body),
    }),
  )
  return answer<T>(response)
}

export async function sendFile<T>(path: string, csrf: string, file: Blob): Promise<T> {
  const response = await sent(() =>
    fetch(path, {
      method: 'POST',
      credentials: 'same-origin',
      headers: { Accept: 'application/json', 'Content-Type': 'text/csv', 'X-SSP-CSRF': csrf },
      body: file,
    }),
  )
  return answer<T>(response)
}
