import { screen, waitFor } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it } from 'vitest'
import { bannerText } from '../../../src/pages/shell/MarketBanner'
import { istTime } from '../../../src/format/time'
import { changes, json } from '../admin/serve'
import { CLOSED, renderAt, signedIn, signedOut } from '../../support/routed'

const CLOSE_1540 = Date.UTC(2026, 9, 30, 10, 10)

describe('the market-hours banner', () => {
  it('shows while market/status says the session is open, with the close in force', async () => {
    renderAt('/', {
      'GET /api/v1/market/status': json({ ...CLOSED, trading_day: true, session_open: true, closes_ts: CLOSE_1540 }),
    })
    expect(await screen.findByRole('status')).toHaveTextContent('Backtesting resumes at the close, 15:40')
  })

  it('says every weekday is held when no holiday is entered, and is absent while closed', () => {
    const open = { ...CLOSED, trading_day: true, session_open: true, closes_ts: CLOSE_1540, holidays_entered: false }
    expect(bannerText(open)).toBe(
      'Backtesting resumes at the close, 15:40. No exchange holiday is entered, so every weekday is held',
    )
    expect(bannerText(CLOSED)).toBeNull()
    expect(bannerText({ ...open, closes_ts: null, holidays_entered: true })).toBe(
      'Backtesting resumes at the close',
    )
    expect(istTime(CLOSE_1540)).toBe('15:40')
  })
})

describe('the shell', () => {
  it('names the user, links the pages and signs out to the login page', async () => {
    let signed = true
    const { sent, router } = renderAt('/', {
      'GET /api/v1/auth/me': (body) => (signed ? signedIn('admin')(body) : signedOut(body)),
      'GET /api/v1/auth/identity': json({ access_email: 'ann@example.com' }),
      'POST /api/v1/auth/logout': () => {
        signed = false
        return new Response(null, { status: 204 })
      },
    })
    expect(await screen.findByText('ann')).toBeInTheDocument()
    for (const name of ['StrategySpace', 'Strategies', 'New strategy', 'Jobs', 'Admin']) {
      expect(screen.getByRole('link', { name })).toBeInTheDocument()
    }
    await userEvent.click(screen.getByRole('button', { name: 'Sign out' }))
    await waitFor(() => expect(router.state.location.pathname).toBe('/login'))
    expect(changes(sent)).toEqual([{ method: 'POST', path: '/api/v1/auth/logout', csrf: 'the-csrf', body: undefined }])
  })

  it('offers the admin link to the admin only', async () => {
    renderAt('/', { 'GET /api/v1/auth/me': signedIn('user') })
    expect(await screen.findByRole('button', { name: 'Sign out' })).toBeInTheDocument()
    expect(screen.queryByRole('link', { name: 'Admin' })).not.toBeInTheDocument()
  })
})
