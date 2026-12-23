import { screen, within } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import { renderAt } from '../../support/routed'
import { AT, MARKET, overview } from './marketFixture'
import { json } from './serve'

function section(name: string) {
  return screen.findByRole('group', { name })
}

describe('AdminMarketPage', () => {
  it("lists the archive's days per source with how many the scan accepted, refused and left out, and their frames", async () => {
    renderAt('/admin/market', { [MARKET]: json(overview) })
    const archive = await section('Archive')
    const headers = within(archive)
      .getAllByRole('columnheader')
      .map((header) => header.textContent)
    expect(headers).toEqual(['Source', 'Days', 'Accepted', 'Refused', 'Left out', 'Frames', 'Refused frames', 'Duplicates', 'First', 'Last'])
    const cells = (name: string) =>
      Array.from(
        (within(archive).getByRole('cell', { name }).closest('tr') as HTMLElement).querySelectorAll('td'),
        (cell) => cell.textContent,
      )
    expect(cells('INDICES/NIFTY')).toEqual(['INDICES/NIFTY', '390', '388', '2', '0', '87,72,310', '14', '0', '2025-04-01', '2026-10-30'])
    expect(cells('STOCKS')).toEqual(['STOCKS', '69', '60', '0', '0', 'unknown', 'unknown', 'unknown', '2026-07-01', '2026-10-30'])
  })

  it('says no archive is configured and why the scan cannot be asked for', async () => {
    renderAt('/admin/market', { [MARKET]: json({ ...overview, scan: null, archive: null }) })
    expect(await screen.findByText('No archive is configured')).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Queue a market scan' })).toBeDisabled()
    expect(screen.getByText('A scan needs the archive.')).toBeInTheDocument()
    expect(screen.queryByRole('group', { name: 'Archive' })).not.toBeInTheDocument()
  })

  it('shows what the store holds, with the way to the storage page', async () => {
    renderAt('/admin/market', { [MARKET]: json(overview) })
    const store = await section('Replay store')
    expect(store).toHaveTextContent('3 days stored, 12.00 GiB of 800 GiB')
    expect(within(store).getByRole('link', { name: 'Open the storage page' })).toHaveAttribute('href', '/admin/storage')
  })

  it('says an unconfigured store replays from the archive', async () => {
    renderAt('/admin/market', {
      [MARKET]: json({
        ...overview,
        store: { configured: false, budget_gib: null, used_bytes: 0, stored_days: 0, days: [] },
      }),
    })
    expect(await section('Replay store')).toHaveTextContent('No budget is set: every day replays from the archive')
  })

  it('says whether the candle folder is set, and whether it can be read', async () => {
    const first = renderAt('/admin/market', { [MARKET]: json(overview) })
    expect(await section('Candles')).toHaveTextContent('The candle folder is not configured')
    first.view.unmount()
    const read = renderAt('/admin/market', { [MARKET]: json({ ...overview, candles: { configured: true, available: true } }) })
    expect(await section('Candles')).toHaveTextContent('Candles are available')
    read.view.unmount()
    renderAt('/admin/market', { [MARKET]: json({ ...overview, candles: { configured: true, available: false } }) })
    expect(await section('Candles')).toHaveTextContent('The candle folder cannot be read')
  })

  it('shows the newest rate and its age', async () => {
    renderAt('/admin/market', { [MARKET]: json(overview) })
    expect(await section('Risk-free rate')).toHaveTextContent('5.25% from 2026-10-01, entered 9 days ago')
  })

  it("names an imported newest rate, unverified, and what is open against RBI's figures", async () => {
    const rate = { ...overview.risk_free_rate, source: 'rbi_import', verified: false }
    const rateImport = { ...overview.rate_import, open: 2 }
    renderAt('/admin/market', { [MARKET]: json({ ...overview, risk_free_rate: rate, rate_import: rateImport }) })
    const found = await section('Risk-free rate')
    expect(found).toHaveTextContent('5.25% from 2026-10-01, from the RBI import, unverified, entered 9 days ago')
    expect(found).toHaveTextContent("2 open against RBI's figures")
    expect(within(found).getByRole('link', { name: 'Open the repo rate' })).toHaveAttribute('href', '/admin/rates')
  })

  it("says the import agrees, is unconfigured, or failed", async () => {
    const agrees = renderAt('/admin/market', { [MARKET]: json(overview) })
    expect(await section('Risk-free rate')).toHaveTextContent("RBI's figures and the table agree")
    agrees.view.unmount()
    const off = renderAt('/admin/market', { [MARKET]: json({ ...overview, rate_import: { ...overview.rate_import, configured: false } }) })
    expect(await section('Risk-free rate')).toHaveTextContent('The rate import is not configured')
    off.view.unmount()
    const last = { job_id: 'j1', status: 'failed', finished_ts: AT, error: 'no changes.json', summary: null }
    renderAt('/admin/market', { [MARKET]: json({ ...overview, rate_import: { ...overview.rate_import, last } }) })
    expect(await section('Risk-free rate')).toHaveTextContent('The last import failed at 2026-10-31 18:00: no changes.json. No rate was entered.')
  })

  it('says one day, today and no rate entered as they are', async () => {
    const rate = overview.risk_free_rate
    const first = renderAt('/admin/market', { [MARKET]: json({ ...overview, risk_free_rate: { ...rate, age_days: 1 } }) })
    expect(await section('Risk-free rate')).toHaveTextContent('entered 1 day ago')
    first.view.unmount()
    const second = renderAt('/admin/market', { [MARKET]: json({ ...overview, risk_free_rate: { ...rate, age_days: 0 } }) })
    expect(await section('Risk-free rate')).toHaveTextContent('entered today')
    second.view.unmount()
    renderAt('/admin/market', { [MARKET]: json({ ...overview, risk_free_rate: null }) })
    expect(await section('Risk-free rate')).toHaveTextContent('no rate entered')
  })

  it('shows when the daily lot refresh ran, its file date and what it did', async () => {
    renderAt('/admin/market', { [MARKET]: json(overview) })
    expect(await section('Daily lot refresh')).toHaveTextContent(
      'Ran 2026-10-31 18:00 on the file of 2026-10-30: 2 added, 1 corrected, 330 unchanged',
    )
  })

  it('says a failed refresh plainly, and that nothing changed', async () => {
    renderAt('/admin/market', {
      [MARKET]: json({
        ...overview,
        lot_refresh: {
          configured: true,
          last: { status: 'failed', finished_ts: AT, error: 'the file passed 268435456 bytes', summary: null },
        },
      }),
    })
    const failure = await screen.findByRole('alert')
    expect(failure).toHaveTextContent(
      'The daily lot refresh failed at 2026-10-31 18:00: the file passed 268435456 bytes. No lot size changed.',
    )
  })

  it('says a refresh that is unconfigured, or that has not run, as it is', async () => {
    const first = renderAt('/admin/market', {
      [MARKET]: json({ ...overview, lot_refresh: { configured: false, last: null } }),
    })
    expect(await section('Daily lot refresh')).toHaveTextContent('The daily lot refresh is not configured')
    first.view.unmount()
    renderAt('/admin/market', { [MARKET]: json({ ...overview, lot_refresh: { configured: true, last: null } }) })
    expect(await section('Daily lot refresh')).toHaveTextContent('The daily lot refresh has not run yet')
  })

  it('says a refresh that was cancelled', async () => {
    renderAt('/admin/market', {
      [MARKET]: json({
        ...overview,
        lot_refresh: { configured: true, last: { status: 'cancelled', finished_ts: AT, error: null, summary: null } },
      }),
    })
    expect(await section('Daily lot refresh')).toHaveTextContent('The last daily lot refresh was cancelled at 2026-10-31 18:00')
  })

  it('shows why the page could not be read', async () => {
    renderAt('/admin/market', { [MARKET]: json({ error: { code: 'internal', message: 'the market failed' } }, 500) })
    expect(await screen.findByRole('alert')).toHaveTextContent('the market failed')
  })
})
