import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'
import { json } from '../pages/admin/serve'
import { renderAt } from '../support/routed'
import { CALL_KEY } from './fixtures'
import { RUN, runRoutes } from './serveRun'

vi.mock('lightweight-charts', async () => (await import('./plotting')).fakeCharts())
vi.mock('../../src/charts/PlotlyFigure', async () => (await import('./plotting')).fakeFigure())

const EVENT = {
  ts: 1792381800000,
  date: '2026-10-19',
  kind: 'order',
  leg: 0,
  key: CALL_KEY,
  detail: { reason: 'entry' },
}
const MISSED = {
  ts: 1792381860000,
  date: '2026-10-20',
  kind: 'entry_missed',
  leg: null,
  key: null,
  detail: 'no second within 60 s',
}

function page(items: unknown[], next: string | null = null, total = items.length) {
  return json({ items, next_cursor: next, total })
}

async function openEvents(extra = {}) {
  const shown = renderAt('/runs/r1', runRoutes({ [`GET ${RUN}/events?limit=500`]: page([EVENT, MISSED]), ...extra }))
  await userEvent.click(await screen.findByRole('tab', { name: 'Events' }))
  return shown
}

describe('the events tab', () => {
  it('lists the decision log, named from each key with no instrument read, blank where an event has no leg', async () => {
    const { sent } = await openEvents()
    const table = await screen.findByRole('table', { name: 'Events' })
    await within(table).findByText('NIFTY 25,000 CE 2026-10-20')
    const rows = within(table).getAllByRole('row')
    expect(
      within(rows[1])
        .getAllByRole('cell')
        .map((cell) => cell.textContent),
    ).toEqual(['2026-10-19', '09:20:00', 'Order', '1', 'NIFTY 25,000 CE 2026-10-20', 'reason entry'])
    expect(
      within(rows[2])
        .getAllByRole('cell')
        .map((cell) => cell.textContent),
    ).toEqual(['2026-10-20', '09:21:00', 'Entry missed', '', '', 'no second within 60 s'])
    expect(screen.getByText('The decision log is the run as executed, whichever view is shown.')).toBeInTheDocument()
    expect(sent.filter((each) => each.path.startsWith('/api/v1/market/instruments'))).toEqual([])
  })

  it('names an event whose key cannot be read as an unknown instrument', async () => {
    await openEvents({ [`GET ${RUN}/events?limit=500`]: page([{ ...EVENT, key: '72' }]) })
    const table = await screen.findByRole('table', { name: 'Events' })
    expect(await within(table).findByText('an unknown instrument')).toBeInTheDocument()
  })

  it('filters by day and by kind through the query', async () => {
    const { sent } = await openEvents({
      [`GET ${RUN}/events?date=2026-10-20&limit=500`]: page([MISSED]),
      [`GET ${RUN}/events?date=2026-10-20&kind=entry_missed&limit=500`]: page([MISSED]),
    })
    await userEvent.type(await screen.findByLabelText('Day'), '2026-10-20')
    expect(within(screen.getByLabelText('Kind')).getByRole('option', { name: 'Entry missed' })).toHaveValue(
      'entry_missed',
    )
    await userEvent.selectOptions(screen.getByLabelText('Kind'), 'Entry missed')
    await waitFor(() =>
      expect(sent.map((each) => each.path)).toContain(`${RUN}/events?date=2026-10-20&kind=entry_missed&limit=500`),
    )
    expect(await screen.findByText('Showing 1 of 1 event')).toBeInTheDocument()
  })

  it('pages with the cursor the server gave', async () => {
    const { sent } = await openEvents({
      [`GET ${RUN}/events?limit=500`]: page([EVENT], 'next', 2),
      [`GET ${RUN}/events?limit=500&cursor=next`]: page([MISSED], null, 2),
    })
    await userEvent.click(await screen.findByRole('button', { name: 'More events' }))
    await waitFor(() => expect(sent.map((each) => each.path)).toContain(`${RUN}/events?limit=500&cursor=next`))
    expect(await screen.findByText('Showing 2 of 2 events')).toBeInTheDocument()
  })

  it('says what an empty log is', async () => {
    await openEvents({ [`GET ${RUN}/events?limit=500`]: page([]) })
    expect(await screen.findByText('No events match')).toBeInTheDocument()
  })
})
