import { screen, waitFor } from '@testing-library/react'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { chartTime } from '../../../src/charts/chartTime'
import { chart, resetCharts } from '../../results/plotting'
import { RUN, runRoutes } from '../../results/serveRun'
import { renderAt } from '../../support/routed'
import { type Later, type Route, held, json } from '../admin/serve'

vi.mock('lightweight-charts', async () => (await import('../../results/plotting')).fakeCharts())
vi.mock('../../../src/charts/PlotlyFigure', async () => (await import('../../results/plotting')).fakeFigure())

const AT = 1792381801000
const MINUTE = 60_000
const MOST_PAGES = 20
const MINUTES = Array.from({ length: 24 }, (_, at) => ({ ts: AT + at * MINUTE, date: '2026-10-19', equity_paise: 100 + at }))
const CURVE = { [`GET ${RUN}/equity?adjustment=base`]: json({ view: 'base', resolution: 'downsampled', points: MINUTES }) }
const FIRST = `GET ${RUN}/fills?limit=500`
const REFUSED = json({ error: { code: 'internal', message: 'the disk is gone' } }, 500)

function after(cursor: string) {
  return `${FIRST}&cursor=${cursor}`
}

function pageOf(at: number, next: string | null, total: number) {
  const items = [{ fill_id: at, ts: AT + at * MINUTE, date: '2026-10-19', leg: 0, side: 'buy', quantity: 65, reason: 'entry' }]
  return { view: 'base', items, next_cursor: next, total }
}

function markedTimes() {
  const marks = chart.markers.setMarkers.mock.calls.at(-1)?.[0] as { time: number }[] | undefined
  return marks?.map((mark) => mark.time)
}

function timesOf(count: number) {
  return Array.from({ length: count }, (_, at) => chartTime(AT + at * MINUTE))
}

const THIN = { view: 'base', resolution: 'downsampled', points: MINUTES, thinned: { points_total: 900, steps_per_day: 1 } }

function open(routes: Record<string, Route | Later>) {
  return renderAt('/runs/r1', { ...runRoutes(CURVE), ...routes })
}

describe("the fills marked on a run's profit", () => {
  beforeEach(resetCharts)

  it('are all of them, read page after page', async () => {
    const { sent } = open({
      [FIRST]: json(pageOf(0, 'second', 3)),
      [after('second')]: json(pageOf(1, 'third', 3)),
      [after('third')]: json(pageOf(2, null, 3)),
    })
    await waitFor(() => expect(markedTimes()).toEqual(timesOf(3)))
    expect(screen.queryByText(/Marked from the first|Reading the fills/)).not.toBeInTheDocument()
    expect(sent.filter(({ path }) => path.includes('/fills?'))).toHaveLength(3)
  })

  it('are said to be on their way while the curve is already drawn', async () => {
    const second = held()
    open({ [FIRST]: json(pageOf(0, 'second', 1200)), [after('second')]: second.route })
    const progress = await screen.findByText('Reading the fills: 1 of 1,200 so far')
    expect(progress.closest('[role=status]')).toBeNull()
    expect(screen.getByRole('img', { name: 'Equity' })).toBeInTheDocument()
    expect(markedTimes() ?? []).toEqual([])
    second.answer(pageOf(1, null, 1200))
    await waitFor(() => expect(markedTimes()).toEqual(timesOf(2)))
    expect(screen.queryByText(/Reading the fills/)).not.toBeInTheDocument()
  })

  it('stay marked as far as they were read when a page fails, and the line says so', async () => {
    open({ [FIRST]: json(pageOf(0, 'second', 1200)), [after('second')]: REFUSED })
    expect(
      await screen.findByText('Marked from the first 1 of 1,200 fills; the rest could not be read: the disk is gone'),
    ).toBeInTheDocument()
    expect(markedTimes()).toEqual(timesOf(1))
    expect(screen.queryByRole('alert')).not.toBeInTheDocument()
  })

  it('are named as unread when the first page fails', async () => {
    open({ [FIRST]: REFUSED })
    expect(await screen.findByRole('alert')).toHaveTextContent('The fills could not be read: the disk is gone')
    expect(screen.queryByText(/Marked from the first/)).not.toBeInTheDocument()
  })

  it('stop at twenty pages, and the line says how many are marked', async () => {
    const pages = Array.from({ length: MOST_PAGES + 1 }, (_, at) => [at === 0 ? FIRST : after(`p${at}`), json(pageOf(at, `p${at + 1}`, 24))] as const)
    const { sent } = open(Object.fromEntries(pages))
    expect(await screen.findByText('Marked from the first 20 of 24 fills')).toBeInTheDocument()
    expect(markedTimes()).toEqual(timesOf(MOST_PAGES))
    expect(sent.filter(({ path }) => path.includes('/fills?'))).toHaveLength(MOST_PAGES)
  })

  it('ask for every point of a thinned curve, where an arrow stands at the next point drawn, and never to zoom in on it', async () => {
    open({ [`GET ${RUN}/equity?adjustment=base`]: json(THIN), [FIRST]: json(pageOf(0, null, 1)) })
    expect(await screen.findByText('Draw all the points, then zoom in, to see each fill at its own time')).toBeInTheDocument()
    expect(markedTimes()).toEqual(timesOf(1))
    expect(screen.queryByText('Zoom in to see the fills')).not.toBeInTheDocument()
  })

  it('are counted where they cannot be marked', async () => {
    const page = pageOf(0, null, 2)
    const removed = { ...page.items[0], fill_id: 9, date: '2026-10-17' }
    open({ [FIRST]: json({ ...page, items: [...page.items, removed] }) })
    expect(await screen.findByText('Not marked: 1 fill on days this view leaves out')).toBeInTheDocument()
    expect(markedTimes()).toEqual(timesOf(1))
  })
})
