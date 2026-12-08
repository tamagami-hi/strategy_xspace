import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it } from 'vitest'
import { renderAt } from '../../support/routed'
import { AT, MARKET, overview } from './marketFixture'
import { changes, confirmChange, json } from './serve'

const CHECK = '/api/v1/admin/market/registry-check'

function section(name: string) {
  return screen.findByRole('group', { name })
}

describe('AdminMarketPage', () => {
  it('shows the registry, its last check and its last rebuild check', async () => {
    renderAt('/admin/market', { [MARKET]: json(overview) })
    const registry = await section('Registry')
    expect(registry).toHaveTextContent('12,614 ids')
    expect(registry).toHaveTextContent('Last check 2026-10-31 18:00: done')
    expect(registry).toHaveTextContent('Last rebuild check 2026-10-31 18:00: reproduced 12,614 keys over 516 source-days')
  })

  it('says one id, one key and one source-day in the singular', async () => {
    const { last_rebuild: rebuild } = overview.registry
    const one = { ...overview.registry, ids: 1, last_rebuild: { ...rebuild, keys: 1, source_days: 1 } }
    renderAt('/admin/market', { [MARKET]: json({ ...overview, registry: one }) })
    const registry = await section('Registry')
    expect(within(registry).getByText('1 id')).toBeInTheDocument()
    expect(within(registry).getByText(/reproduced 1 key over 1 source-day$/)).toBeInTheDocument()
  })

  it('says plainly when a rebuild check did not reproduce the registry', async () => {
    const differs = { reproduced: false, source_days: 516, keys: 12610, difference: 'id 72 differs', finished_ts: AT }
    renderAt('/admin/market', {
      [MARKET]: json({ ...overview, registry: { ...overview.registry, last_rebuild: differs } }),
    })
    expect(await screen.findByRole('alert')).toHaveTextContent(
      'The last rebuild check did not reproduce the registry: id 72 differs',
    )
  })

  it('says plainly when the last registry check failed', async () => {
    renderAt('/admin/market', {
      [MARKET]: json({
        ...overview,
        registry: { ...overview.registry, last_check: { status: 'failed', finished_ts: AT, error: 'a bad record' } },
      }),
    })
    expect(await screen.findByRole('alert')).toHaveTextContent('The last registry check failed: a bad record')
  })

  it('says when no check has run yet', async () => {
    renderAt('/admin/market', {
      [MARKET]: json({ ...overview, registry: { ...overview.registry, ids: 0, last_check: null, last_rebuild: null } }),
    })
    const registry = await section('Registry')
    expect(registry).toHaveTextContent('No check has run yet')
    expect(registry).toHaveTextContent('No rebuild check has run yet')
  })

  it("lists the archive's days per source with how many are registered", async () => {
    renderAt('/admin/market', { [MARKET]: json(overview) })
    const row = (await screen.findByRole('cell', { name: 'STOCKS' })).closest('tr') as HTMLElement
    expect(within(row).getByText('69')).toBeInTheDocument()
    expect(within(row).getByText('60')).toBeInTheDocument()
    expect(within(row).getByText('2026-07-01')).toBeInTheDocument()
    expect(within(row).getByText('2026-10-30')).toBeInTheDocument()
  })

  it('says no archive is configured and why the check cannot be asked for', async () => {
    renderAt('/admin/market', { [MARKET]: json({ ...overview, registry: null, archive: null }) })
    expect(await screen.findByText('No archive is configured')).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Queue a registry check' })).toBeDisabled()
    expect(screen.getByText('A check needs the archive.')).toBeInTheDocument()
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

  it('says what candles wait for and when they are there', async () => {
    const first = renderAt('/admin/market', { [MARKET]: json(overview) })
    expect(await section('Candles')).toHaveTextContent('no candle data yet')
    first.view.unmount()
    renderAt('/admin/market', { [MARKET]: json({ ...overview, candles: { available: true } }) })
    expect(await section('Candles')).toHaveTextContent('Candles are available')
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

  it('queues a registry check after naming what it does, and says it may wait', async () => {
    const { sent } = renderAt('/admin/market', {
      [MARKET]: json(overview),
      [`POST ${CHECK}`]: json({ job_id: 'j1' }, 202),
    })
    await userEvent.click(await screen.findByRole('button', { name: 'Queue a registry check' }))
    expect(changes(sent)).toEqual([])
    await confirmChange(/registry check.*rebuild check.*held while the session is open/)
    expect(await screen.findByRole('status')).toHaveTextContent('The registry check is queued')
    await waitFor(() => expect(changes(sent)).toHaveLength(1))
    expect(changes(sent)[0]).toEqual({ method: 'POST', path: CHECK, csrf: 'the-csrf', body: undefined })
  })

  it('shows the refusal of a check', async () => {
    renderAt('/admin/market', {
      [MARKET]: json(overview),
      [`POST ${CHECK}`]: json({ error: { code: 'unconfigured', message: 'the archive is not configured' } }, 422),
    })
    await userEvent.click(await screen.findByRole('button', { name: 'Queue a registry check' }))
    await confirmChange('registry check')
    expect(await screen.findByRole('alert')).toHaveTextContent('the archive is not configured')
  })

  it('shows why the page could not be read', async () => {
    renderAt('/admin/market', { [MARKET]: json({ error: { code: 'internal', message: 'the market failed' } }, 500) })
    expect(await screen.findByRole('alert')).toHaveTextContent('the market failed')
  })
})
