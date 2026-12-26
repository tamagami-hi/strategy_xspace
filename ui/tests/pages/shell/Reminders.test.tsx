import { screen, within } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import type { Reminder } from '../../../src/api/types'
import { me } from '../admin/serve'
import { renderAt } from '../../support/routed'

const ME = 'GET /api/v1/auth/me'
const AT = 1_793_449_800_000
const FAILED: Reminder = { kind: 'lot_refresh_failed', failed_ts: AT, error: 'the file passed 268435456 bytes' }
const STALE: Reminder = { kind: 'risk_free_rate_stale', last_entered_ts: null, last_fetched_ts: null, in_force: null }
const TOLD = 'The lot refresh failed at 2026-10-31 18:00: the file passed 268435456 bytes. No lot size changed.'

function asUser(reminders: Reminder[]) {
  return () =>
    Response.json({
      user: { id: 'u2', username: 'ben', role: 'user', must_change_password: false },
      csrf_token: 'the-csrf',
      access_email: 'ben@example.com',
      session_expires_ts: 0,
      reminders,
    })
}

describe("the shell's reminders", () => {
  it.each(['/', '/jobs', '/admin/users'])('tells the admin of a failed lot refresh on %s, when and why', async (path) => {
    renderAt(path, { [ME]: me([FAILED]) })
    expect(await screen.findByText(/^The lot refresh failed at/)).toHaveTextContent(TOLD)
  })

  it('names the way to the market page', async () => {
    renderAt('/', { [ME]: me([FAILED]) })
    const told = await screen.findByText(/^The lot refresh failed at/)
    expect(within(told).getByRole('link', { name: 'Open the market page' })).toHaveAttribute('href', '/admin/market')
  })

  it('stands beside the rate reminder', async () => {
    renderAt('/', { [ME]: me([STALE, FAILED]) })
    expect(await screen.findByText(/^The lot refresh failed at/)).toBeInTheDocument()
    expect(screen.getByText('Enter the repo rate: none is in force yet')).toBeInTheDocument()
  })

  it('leaves the reason out when the job gave none', async () => {
    renderAt('/', { [ME]: me([{ ...FAILED, error: null }]) })
    expect(await screen.findByText(/^The lot refresh failed at/)).toHaveTextContent(
      'The lot refresh failed at 2026-10-31 18:00. No lot size changed.',
    )
  })

  it('tells nobody but the admin', async () => {
    renderAt('/', { [ME]: asUser([FAILED]) })
    expect(await screen.findByRole('button', { name: 'Account: ben' })).toBeInTheDocument()
    expect(screen.queryByText(/^The lot refresh failed at/)).not.toBeInTheDocument()
  })

  it('says nothing when no refresh failed', async () => {
    renderAt('/', { [ME]: me([STALE]) })
    await screen.findByText('Enter the repo rate: none is in force yet')
    expect(screen.queryByText(/^The lot refresh failed at/)).not.toBeInTheDocument()
  })
})
