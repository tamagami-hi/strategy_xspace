import { screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { renderAt } from '../support/routed'
import { resetCharts } from './lightweightCharts'
import { DAY, PATH, replayRoutes, watch } from './page'

vi.mock('lightweight-charts', async () => (await import('./lightweightCharts')).fakeCharts())

const SUBTITLE = 'One day, watched second by second'

function strip() {
  return within(screen.getByRole('group', { name: 'The day watched' }))
}

describe('the space above a watched day', () => {
  beforeEach(() => {
    localStorage.clear()
    resetCharts()
  })

  it('shows the page header and its line while no day is open', async () => {
    renderAt(PATH, replayRoutes())
    expect(await screen.findByText(SUBTITLE)).toBeVisible()
    expect(screen.getByRole('heading', { name: 'Replay', level: 1 })).toBeVisible()
  })

  it('folds the header and the watching line into the clock strip, one row above the charts', async () => {
    await watch()
    expect(strip().getByRole('timer', { name: 'Replay clock' })).toBeInTheDocument()
    expect(strip().getByText(`Watching ${DAY}, NIFTY, without a strategy`)).toBeInTheDocument()
    expect(strip().getByRole('button', { name: 'Change the day' })).toHaveAttribute('aria-expanded', 'false')
    expect(strip().getByRole('group', { name: 'Charts shown' })).toBeInTheDocument()
    expect(screen.queryByText(SUBTITLE)).not.toBeInTheDocument()
    expect(screen.getByRole('heading', { name: 'Replay', level: 1 })).toBeInTheDocument()
  })

  it('opens the picker above the strip to change the day, and folds it again to keep it', async () => {
    await watch()
    await userEvent.click(strip().getByRole('button', { name: 'Change the day' }))
    const form = screen.getByRole('form', { name: 'Open a day' })
    expect(form).toBeVisible()
    expect(strip().getByRole('button', { name: 'Keep this day' })).toHaveAttribute('aria-controls', form.id)
    await userEvent.click(strip().getByRole('button', { name: 'Keep this day' }))
    expect(screen.queryByRole('form', { name: 'Open a day' })).not.toBeInTheDocument()
  })
})
