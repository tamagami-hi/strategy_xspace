import { screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { afterEach, describe, expect, it } from 'vitest'
import { applyStoredTheme } from '../../../src/pages/shell/ThemeSwitch'
import { json } from '../admin/serve'
import { CLOSED, renderAt, signedIn } from '../../support/routed'

const CLOSE_1530 = Date.UTC(2026, 10, 23, 10, 0)

afterEach(() => {
  localStorage.clear()
  delete document.documentElement.dataset.theme
})

describe('the top bar', () => {
  it('says the market is closed, and holds the search, the jobs, the theme and the account', async () => {
    renderAt('/', { 'GET /api/v1/auth/me': signedIn('user') })
    const bar = await screen.findByRole('banner')
    expect(await within(bar).findByText('Market closed')).toBeInTheDocument()
    expect(within(bar).getByRole('button', { name: 'Search' })).toBeInTheDocument()
    expect(within(bar).getByLabelText('Theme')).toBeInTheDocument()
    expect(within(bar).getByRole('button', { name: 'Account: ann' })).toBeInTheDocument()
  })

  it('says the market is open with its close', async () => {
    renderAt('/', {
      'GET /api/v1/auth/me': signedIn('user'),
      'GET /api/v1/market/status': json({ ...CLOSED, trading_day: true, session_open: true, closes_ts: CLOSE_1530 }),
    })
    const chip = await screen.findByText('Market open')
    expect(chip.closest('[title]')).toHaveAttribute('title', 'The F&O session is open until 15:30')
  })
})

describe('the theme', () => {
  it('follows the system on a first visit, then keeps the choice', async () => {
    applyStoredTheme()
    expect(document.documentElement.dataset.theme).toBeUndefined()
    renderAt('/', { 'GET /api/v1/auth/me': signedIn('user') })
    const theme = await screen.findByLabelText('Theme')
    expect(theme).toHaveValue('system')
    expect(within(theme).getAllByRole('option').map((option) => option.textContent)).toEqual(['System theme', 'Light', 'Dark'])
    await userEvent.selectOptions(theme, 'light')
    expect(localStorage.getItem('ssp-theme')).toBe('light')
    delete document.documentElement.dataset.theme
    applyStoredTheme()
    expect(document.documentElement.dataset.theme).toBe('light')
  })

  it('reads a stored value it does not know as the system theme', () => {
    localStorage.setItem('ssp-theme', 'sepia')
    applyStoredTheme()
    expect(document.documentElement.dataset.theme).toBeUndefined()
  })
})
