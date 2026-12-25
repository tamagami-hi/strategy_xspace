import { waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { LADDER_TITLE } from '../../../src/replay/charts/indicatorLines'
import { json } from '../../pages/admin/serve'
import { chartOf, resetCharts } from '../../replay/lightweightCharts'
import { DETAIL } from '../fixtures'
import { RUN } from '../serveRun'
import { CAPITAL } from './made'
import { POINTS, opened } from './serveSummary'

vi.mock('lightweight-charts', async () => (await import('../../replay/lightweightCharts')).fakeCharts())
vi.mock('../../../src/charts/PlotlyFigure', async () => (await import('../plotting')).fakeFigure())

const EQUITY = `GET ${RUN}/equity?adjustment=base`
const START = Date.parse('2026-01-05T09:20:00+05:30')
const MINUTE = 60_000
const CARD = 'Profit so far, day by day'
const PAISE = POINTS.map((point) => point.equity_paise)
const PERCENT = PAISE.map((paise) => (paise / CAPITAL) * 100)
const NO_CAPITAL = 'This run was set up without a capital, so there is no percentage of it.'

function units(card: HTMLElement) {
  return within(within(card).getByRole('group', { name: 'Show the profit in' })).getAllByRole('button')
}

function pressed(card: HTMLElement) {
  return units(card).filter((button) => button.getAttribute('aria-pressed') === 'true').map((button) => button.textContent)
}

function drawnValues() {
  return chartOf('Equity').data().map((datum) => datum.value)
}

function axisText(value: number) {
  const { mock } = chartOf('Equity').series().applyOptions
  const [{ priceFormat }] = mock.calls.findLast(([options]) => 'priceFormat' in options) ?? [{}]
  return priceFormat.formatter(value)
}

async function openedCard(extra = {}, count = POINTS.length) {
  const { panel, view } = await opened(extra)
  const card = await panel.findByRole('region', { name: CARD })
  await waitFor(() => expect(chartOf('Equity').data()).toHaveLength(count))
  return { card, view }
}

describe('the ₹ / % switch of the profit chart (UI-31)', () => {
  beforeEach(() => {
    resetCharts()
    localStorage.clear()
  })
  afterEach(() => localStorage.clear())

  it('draws rupees until % is chosen, then the same curve as a percentage of the capital, and back', async () => {
    const { card } = await openedCard()
    expect(units(card).map((button) => button.textContent)).toEqual(['₹', '%'])
    expect(pressed(card)).toEqual(['₹'])
    expect(card).toHaveTextContent('The running total in rupees.')
    expect(drawnValues()).toEqual(PAISE)
    await userEvent.click(within(card).getByRole('button', { name: 'Percent of the capital' }))
    expect(pressed(card)).toEqual(['%'])
    expect(card).toHaveTextContent('The running total as a percentage of the capital, ₹3,00,000. The shaded part is the biggest fall and the climb back.')
    expect(card).not.toHaveTextContent('in rupees')
    expect(drawnValues()).toEqual(PERCENT)
    expect(axisText(-1.5)).toBe('-1.50%')
    await userEvent.click(within(card).getByRole('button', { name: 'Rupees' }))
    expect(drawnValues()).toEqual(PAISE)
    expect(axisText(-346_903)).toBe('-₹3,469.03')
  })

  it('is worked from the keyboard', async () => {
    const { card } = await openedCard()
    units(card)[1].focus()
    await userEvent.keyboard('{Enter}')
    expect(pressed(card)).toEqual(['%'])
  })

  it('draws the ladder on the curve in the same unit', async () => {
    const points = Array.from({ length: 20 }, (_, at) => ({ ts: START + at * MINUTE, date: '2026-01-05', equity_paise: at * at * 1_000 }))
    const { card } = await openedCard({ [EQUITY]: json({ view: 'base', resolution: 'downsampled', points }) }, points.length)
    await userEvent.click(within(card).getByRole('button', { name: /^Indicators/ }))
    await userEvent.click(within(card).getByRole('checkbox', { name: LADDER_TITLE }))
    const ladder = () => chartOf('Equity').line(LADDER_TITLE)?.data().map(({ value }) => value) ?? []
    await waitFor(() => expect(ladder()).toHaveLength(points.length))
    const inRupees = ladder()
    await userEvent.click(within(card).getByRole('button', { name: 'Percent of the capital' }))
    expect(ladder().slice(0, 7).every((value) => value === undefined)).toBe(true)
    ladder().slice(7).forEach((value, at) => expect(value).toBeCloseTo(((inRupees[at + 7] ?? Number.NaN) / CAPITAL) * 100, 9))
  })

  it('is remembered in the browser, for this run and the next', async () => {
    const first = await openedCard()
    await userEvent.click(within(first.card).getByRole('button', { name: 'Percent of the capital' }))
    first.view.unmount()
    const again = await openedCard()
    expect(pressed(again.card)).toEqual(['%'])
    expect(drawnValues()).toEqual(PERCENT)
    await userEvent.click(within(again.card).getByRole('button', { name: 'Rupees' }))
    again.view.unmount()
    expect(pressed((await openedCard()).card)).toEqual(['₹'])
  })

  it('takes a word it does not know as rupees', async () => {
    localStorage.setItem('ssp-profit-unit', 'dollars')
    expect(pressed((await openedCard()).card)).toEqual(['₹'])
  })

  it('offers rupees alone on a run with no capital, says why, and keeps the choice for the next run', async () => {
    localStorage.setItem('ssp-profit-unit', 'percent')
    const { card } = await openedCard({ [`GET ${RUN}`]: json({ ...DETAIL, capital_paise: null }) })
    expect(within(card).queryByRole('group', { name: 'Show the profit in' })).not.toBeInTheDocument()
    expect(card).toHaveTextContent(`The running total in rupees. ${NO_CAPITAL}`)
    expect(drawnValues()).toEqual(PAISE)
    expect(localStorage.getItem('ssp-profit-unit')).toBe('percent')
  })
})
