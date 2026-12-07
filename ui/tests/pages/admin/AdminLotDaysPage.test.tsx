import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it } from 'vitest'
import { renderAt } from '../../support/routed'
import { AT, MARKET, overview } from './marketFixture'
import { type Route, changes, confirmChange, json } from './serve'

const COVERAGE = 'GET /api/v1/admin/lot-days?limit=500'
const DOWNLOADS = 'GET /api/v1/admin/lot-days/downloads?limit=100'
const DAY_28 = 'GET /api/v1/admin/lot-days/2026-10-28?limit=500'
const DAY_29 = 'GET /api/v1/admin/lot-days/2026-10-29?limit=500'
const DAY_29_DISAGREEING = 'GET /api/v1/admin/lot-days/2026-10-29?limit=500&disagreeing=true'

function page<Row>(items: Row[]) {
  return { items, next_cursor: null, total: items.length }
}

const read = (lots: number, error: string | null = null) => ({
  file: 'NSE_FO_contract_29102026.csv.gz',
  sha256: 'ab',
  lots,
  read_ts: AT,
  error,
})

const coverage = page([
  { date: '2026-10-29', market_day: true, nse: read(812), dhan: read(1104), stands: 'dhan', disagreements: 1 },
  { date: '2026-10-28', market_day: true, nse: read(0, 'no FUTSTK row'), dhan: read(7), stands: 'dhan', disagreements: 0 },
  { date: '2026-10-27', market_day: true, nse: read(790), dhan: null, stands: 'nse', disagreements: 0 },
  { date: '2026-10-26', market_day: true, nse: null, dhan: null, stands: null, disagreements: 0 },
])

const FAILED = json({ error: { code: 'internal', message: 'the service is unavailable' } }, 500)

function held(): { route: Route; answer: () => void } {
  let answer = () => {}
  const waiting = new Promise<Response>((resolve) => {
    answer = () => resolve(Response.json(page([])))
  })
  return { route: (() => waiting) as unknown as Route, answer }
}

const reliance = {
  underlying: 'RELIANCE',
  instrument_kind: 'stock_future',
  expiry_date: '2026-12-29',
  lot_size: 500,
  source: 'dhan',
  nse_lot: 400,
  nse_date: '2026-10-28',
  dhan_lot: 500,
  disagrees: true,
}

const lots = page([
  {
    underlying: 'NIFTY',
    instrument_kind: 'index_option',
    expiry_date: '2026-11-03',
    lot_size: 65,
    source: 'dhan',
    nse_lot: 65,
    nse_date: '2026-10-29',
    dhan_lot: 65,
    disagrees: false,
  },
  reliance,
  {
    underlying: 'RELIANCE',
    instrument_kind: 'equity',
    expiry_date: null,
    lot_size: 1,
    source: 'dhan',
    nse_lot: null,
    nse_date: null,
    dhan_lot: 1,
    disagrees: false,
  },
])

const downloads = page([
  {
    job_id: 'j2',
    date: '2026-10-29',
    status: 'done',
    created_ts: AT,
    started_ts: AT,
    finished_ts: AT,
    error: null,
    summary: { file_date: '2026-10-29', lots: 1104, added: 2, corrected: 0, unchanged: 1102, disagreements: 1 },
  },
  {
    job_id: 'j1',
    date: '2026-10-28',
    status: 'failed',
    created_ts: AT,
    started_ts: AT,
    finished_ts: AT,
    error: 'HTTP status server error (503 Service Unavailable)',
    summary: null,
  },
  {
    job_id: 'j0',
    date: '2026-10-27',
    status: 'done',
    created_ts: AT,
    started_ts: AT,
    finished_ts: AT,
    error: null,
    summary: { file_date: '2026-10-27', lots: 1100, kept: null, kept_error: 'lots/dhan: the disk is full' },
  },
])

const routes = {
  [MARKET]: json(overview),
  [COVERAGE]: json(coverage),
  [DOWNLOADS]: json(downloads),
  [DAY_29]: json(lots),
  [DAY_29_DISAGREEING]: json(page([reliance])),
  [DAY_28]: json(page([])),
}

function table(name: string) {
  return screen.findByRole('table', { name })
}

describe('AdminLotDaysPage', () => {
  it("opens on the latest day read and shows each lot's source, Dhan's standing over a differing NSE lot", async () => {
    renderAt('/admin/lot-days', routes)
    expect(await screen.findByRole('heading', { level: 1, name: 'Lots by day' })).toBeInTheDocument()
    const day = await table('Lots on 2026-10-29')
    const rows = await within(day).findAllByRole('row')
    expect(rows.map((row) => row.textContent)).toEqual([
      'UnderlyingKindExpiryLotSourceNSEDhanDisagreement',
      'NIFTYIndex option2026-11-0365Dhan and NSE6565',
      "RELIANCEStock future2026-12-29500Dhan, NSE differs400 from 2026-10-28500NSE 400, Dhan 500: Dhan's stands",
      'RELIANCECashnone1Dhan1',
    ])
    expect(screen.getByLabelText('Day')).toHaveValue('2026-10-29')
    expect(screen.getByText(/NSE's file is matched against it: where the two differ, Dhan's stands/)).toBeInTheDocument()
  })

  it('lists only the disagreements when asked', async () => {
    const { sent } = renderAt('/admin/lot-days', routes)
    await table('Lots on 2026-10-29')
    await userEvent.click(screen.getByRole('checkbox', { name: 'Only disagreements' }))
    await waitFor(() => expect(sent.map((each) => each.path)).toContain(DAY_29_DISAGREEING.slice(4)))
    const day = await table('Lots on 2026-10-29')
    await waitFor(() => expect(within(day).getAllByRole('row')).toHaveLength(2))
  })

  it('shows the coverage newest first with what each source gave, which stands and a refused file', async () => {
    renderAt('/admin/lot-days', routes)
    const covered = await table('Coverage by source')
    const rows = within(covered).getAllByRole('row').map((row) => row.textContent)
    expect(rows).toEqual([
      'DayNSEDhanStandsDisagreements',
      '2026-10-29812 lots1,104 lotsDhan1',
      '2026-10-28refused: no FUTSTK row7 lotsDhan',
      '2026-10-27790 lotsnot readNSE',
      '2026-10-26not readnot read',
    ])
    expect(within(covered).getByText('refused: no FUTSTK row')).toHaveClass(/problem/)
  })

  it('picks another day from the coverage', async () => {
    const { sent } = renderAt('/admin/lot-days', routes)
    const covered = await table('Coverage by source')
    await userEvent.click(within(covered).getByRole('button', { name: '2026-10-28' }))
    expect(await screen.findByText('No lot is read for this day')).toBeInTheDocument()
    expect(sent.map((each) => each.path)).toContain(DAY_28.slice(4))
    expect(screen.getByLabelText('Day')).toHaveValue('2026-10-28')
    await userEvent.click(screen.getByRole('button', { name: 'Latest day' }))
    expect(await table('Lots on 2026-10-29')).toBeInTheDocument()
  })

  it('lists the downloads with their results', async () => {
    renderAt('/admin/lot-days', routes)
    const listed = await table('Dhan downloads')
    await within(listed).findByText('1,104 lots recorded, 2 added, 0 corrected, 1,102 unchanged, 1 disagreement')
    expect(
      within(listed).getByText('failed: HTTP status server error (503 Service Unavailable). No lot changed.'),
    ).toHaveClass(/problem/)
    expect(within(listed).getByText('1,100 lots recorded; the file was not kept: lots/dhan: the disk is full')).toHaveClass(
      /problem/,
    )
  })

  it("downloads Dhan's file now when asked", async () => {
    const { sent } = renderAt('/admin/lot-days', {
      ...routes,
      'POST /api/v1/admin/market/lot-refresh': json({ job_id: 'j3' }, 202),
    })
    await userEvent.click(await screen.findByRole('button', { name: "Download Dhan's file now" }))
    await confirmChange("Download Dhan's instrument master now")
    await waitFor(() => expect(changes(sent).map((each) => each.path)).toEqual(['/api/v1/admin/market/lot-refresh']))
  })

  it("never shows one day's rows under another day's title while it reads", async () => {
    const pending = held()
    renderAt('/admin/lot-days', { ...routes, [DAY_28]: pending.route })
    const covered = await table('Coverage by source')
    await userEvent.click(within(covered).getByRole('button', { name: '2026-10-28' }))
    expect(await screen.findByText('Reading the lots of 2026-10-28')).toBeInTheDocument()
    expect(screen.queryByRole('table', { name: 'Lots on 2026-10-29' })).not.toBeInTheDocument()
    expect(screen.queryByText('NIFTY')).not.toBeInTheDocument()
    expect(screen.queryByText(/of 3 lots/)).not.toBeInTheDocument()
    pending.answer()
    expect(await screen.findByText('No lot is read for this day')).toBeInTheDocument()
  })

  it('keeps the day picker, the coverage and the download when a day cannot be read', async () => {
    renderAt('/admin/lot-days', { ...routes, [DAY_28]: FAILED })
    const covered = await table('Coverage by source')
    await userEvent.click(within(covered).getByRole('button', { name: '2026-10-28' }))
    expect(await screen.findByText(/The lots of 2026-10-28 could not be read/)).toBeInTheDocument()
    expect(screen.getByLabelText('Day')).toHaveValue('2026-10-28')
    expect(screen.getByRole('table', { name: 'Coverage by source' })).toBeInTheDocument()
    expect(screen.getByRole('button', { name: "Download Dhan's file now" })).toBeEnabled()
    await userEvent.click(screen.getByRole('button', { name: 'Latest day' }))
    expect(await table('Lots on 2026-10-29')).toBeInTheDocument()
  })

  it('draws the page when the market data cannot be read, the download alone off', async () => {
    renderAt('/admin/lot-days', { ...routes, [MARKET]: FAILED })
    expect(await table('Lots on 2026-10-29')).toBeInTheDocument()
    expect(screen.getByRole('table', { name: 'Coverage by source' })).toBeInTheDocument()
    expect(screen.getByRole('button', { name: "Download Dhan's file now" })).toBeDisabled()
  })

  it('opens on the latest day read even when newer days were not read', async () => {
    const newest = { date: '2026-10-30', market_day: true, nse: null, dhan: null, stands: null, disagreements: 0 }
    const first = { ...coverage, items: [newest, ...coverage.items], next_cursor: 'older', total: 40 }
    renderAt('/admin/lot-days', { ...routes, [COVERAGE]: json(first) })
    expect(await table('Lots on 2026-10-29')).toBeInTheDocument()
  })

  it('says when no day is read yet', async () => {
    renderAt('/admin/lot-days', { ...routes, [COVERAGE]: json(page([])), [DOWNLOADS]: json(page([])) })
    expect(await screen.findByText("No day's lots are read yet")).toBeInTheDocument()
    expect(screen.getByText('No NSE or Dhan file is read yet')).toBeInTheDocument()
    expect(await screen.findByText("Dhan's file has not been downloaded yet")).toBeInTheDocument()
  })
})
