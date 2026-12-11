import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it } from 'vitest'
import type { RateImportState, RateUndated } from '../../../src/api/types/admin'
import { AdminRatesPage } from '../../../src/pages/admin/AdminRatesPage'
import { renderAt } from '../../support/routed'
import { changes, confirmChange, json, me, renderWithClient, serve } from './serve'
const RATES = '/api/v1/admin/risk-free-rates'
const IMPORT = '/api/v1/admin/rates/import'
const PPB = 10_000_000
const ADMIN = { id: 'u1', username: 'admin' }
const row = (id: number, from: string, pct: string, imported: boolean, verified = false) => ({
  id,
  effective_from: from,
  rate_pct: pct,
  rate_ppb: Math.round(Number(pct) * PPB),
  source: imported ? 'rbi_import' : 'admin',
  entered_by: imported ? null : ADMIN,
  entered_ts: 0,
  verified: verified ? { by: ADMIN, ts: 0 } : null,
  evidence: imported ? { previous_pct: '5.50' } : null,
  note: null,
})
const undated = (resolvedBy: number | null): RateUndated => ({
  change: {
    rate_ppb: 6 * PPB,
    effective_from: null,
    basis: 'unknown_date',
    previous_ppb: 5.25 * PPB,
    last_week_before: '2026-11-13',
    first_week_at_rate: '2026-11-20',
    evidence: {},
  },
  resolved_by: resolvedBy,
})
const FINISHED_TS = Date.UTC(2026, 11, 7, 12, 0)
const state = (overrides: Partial<RateImportState> = {}): RateImportState => ({
  configured: true,
  last: {
    job_id: 'j1',
    status: 'done',
    finished_ts: FINISHED_TS,
    error: null,
    summary: {
      sha256: { changes: 'a'.repeat(64), observations: 'b'.repeat(64) },
      newest_week: { week_ended: '2026-12-04', rate_ppb: 5.25 * PPB },
      entered: [],
    },
  },
  folder_changed: false,
  open: 0,
  waiting: false,
  disagreements: [],
  undated: [],
  ...overrides,
})
function page(imported: RateImportState, rows = [row(7, '2025-12-05', '5.25', true), row(3, '2025-06-06', '5.50', false)]) {
  const sent = serve({
    'GET /api/v1/auth/me': me(),
    [`GET ${RATES}`]: json({ items: rows }),
    [`GET ${IMPORT}`]: json(imported),
    [`POST ${IMPORT}`]: json({ job_id: 'j2' }, 202),
    [`POST ${RATES}/7/verify`]: json(row(7, '2025-12-05', '5.25', true, true)),
    [`POST ${RATES}`]: json(row(9, '2026-12-05', '5.00', false), 201),
  })
  renderWithClient(<AdminRatesPage />)
  return sent
}
describe('Admin -> Rates, the import', () => {
  it('names each row by its source and marks an imported row unverified with a Verify button', async () => {
    const sent = page(state())
    const table = await screen.findByRole('table', { name: 'The RBI repo rate' })
    await within(table).findByText('2025-06-06')
    const imported = within(table).getByText('2025-12-05').closest('tr') as HTMLElement
    const entered = within(table).getByText('2025-06-06').closest('tr') as HTMLElement
    expect(imported).toHaveTextContent('RBI import')
    expect(within(imported).getByText('Unverified')).toBeInTheDocument()
    expect(entered).toHaveTextContent('Admin: admin')
    expect(within(entered).queryByText('Unverified')).not.toBeInTheDocument()
    expect(within(entered).queryByRole('button', { name: /Verify/ })).not.toBeInTheDocument()
    await userEvent.click(within(imported).getByRole('button', { name: 'Verify the rate from 2025-12-05' }))
    await confirmChange('Verify the imported repo rate 5.25% from 2025-12-05')
    await waitFor(() => expect(changes(sent)).toHaveLength(1))
    expect(changes(sent)[0]).toEqual({ method: 'POST', path: `${RATES}/7/verify`, csrf: 'the-csrf', body: {} })
  })
  it('says who verified an imported row once it is', async () => {
    page(state(), [row(7, '2025-12-05', '5.25', true, true)])
    const table = await screen.findByRole('table', { name: 'The RBI repo rate' })
    const imported = (await within(table).findByText('2025-12-05')).closest('tr') as HTMLElement
    expect(imported).toHaveTextContent('Verified by admin')
    expect(within(imported).queryByText('Unverified')).not.toBeInTheDocument()
  })
  it('says when the folder was last read, its newest week and the files read, and imports on asking', async () => {
    const sent = page(state({ folder_changed: true }))
    const line = await screen.findByRole('region', { name: "RBI's figures" })
    await within(line).findByText(/Last read/)
    expect(line).toHaveTextContent('Last read 2026-12-07 17:30: the newest week ended 2026-12-04 at 5.25%, no row entered')
    expect(line).toHaveTextContent(`changes.json ${'a'.repeat(12)}`)
    expect(line).toHaveTextContent(`observations.jsonl ${'b'.repeat(12)}`)
    expect(line).toHaveTextContent('The files on disk have changed since')
    await userEvent.click(within(line).getByRole('button', { name: 'Import now' }))
    await confirmChange("Read RBI's figures from the repo-rate folder now")
    await waitFor(() => expect(changes(sent)).toHaveLength(1))
    expect(changes(sent)[0]).toMatchObject({ method: 'POST', path: IMPORT, csrf: 'the-csrf' })
  })
  it('says the import is unconfigured without the folder, and why a failed one entered nothing', async () => {
    page(state({ configured: false, last: null }))
    const line = await screen.findByRole('region', { name: "RBI's figures" })
    await within(line).findByText(/not configured/)
    expect(line).toHaveTextContent('The rate import is not configured: it needs SSP_RATES_DIR')
    expect(within(line).getByRole('button', { name: 'Import now' })).toBeDisabled()
  })
  it('says a failed import entered nothing, with its reason', async () => {
    page(state({ last: { job_id: 'j1', status: 'failed', finished_ts: FINISHED_TS, error: 'changes.json line 3: bad JSON', summary: null } }))
    expect(await screen.findByRole('alert')).toHaveTextContent(
      'The last import failed at 2026-12-07 17:30: changes.json line 3: bad JSON. No rate was entered.',
    )
  })
  it("words each disagreement with what differs and since when", async () => {
    page(
      state({
        disagreements: [
          { kind: 'same_date', effective_from: '2025-12-05', row_id: 7, row_ppb: 5.5 * PPB, rbi_ppb: 5.25 * PPB },
          { kind: 'not_entered', effective_from: '2025-10-01', rbi_ppb: 5.5 * PPB },
          {
            kind: 'observed',
            week_ended: '2026-11-27',
            rbi_ppb: 5.25 * PPB,
            row: { id: 3, effective_from: '2025-06-06', rate_ppb: 5.5 * PPB },
            seen: 'observation',
          },
          { kind: 'observed', week_ended: '2025-01-03', rbi_ppb: 6.5 * PPB, row: null, seen: 'evidence' },
        ],
      }),
    )
    const panel = await screen.findByRole('region', { name: 'Disagreements with RBI' })
    const lines = within(panel).getAllByRole('listitem').map((each) => each.textContent)
    expect(lines[0]).toContain("RBI's rate from 2025-12-05 is 5.25%, and the row from that date says 5.5%.")
    expect(lines[1]).toContain('RBI moved the rate to 5.5% from 2025-10-01, and the table has no row from that date.')
    expect(lines[2]).toContain("In the week ended 2026-11-27 RBI's rate was 5.25%, and the table's was 5.5%, from the row of 2025-06-06.")
    expect(lines[3]).toContain("In the week ended 2025-01-03 RBI's rate was 6.5%, and the table has no rate in force.")
  })
  it('prefills the entry form from a disagreement, so the row is the admin\u2019s own entry', async () => {
    const sent = page(state({ disagreements: [{ kind: 'not_entered', effective_from: '2026-12-05', rbi_ppb: 5 * PPB }] }))
    const panel = await screen.findByRole('region', { name: 'Disagreements with RBI' })
    await userEvent.click(within(panel).getByRole('button', { name: 'Enter this row' }))
    const form = screen.getByRole('form', { name: 'Enter a rate' })
    expect(within(form).getByLabelText('From')).toHaveValue('2026-12-05')
    expect(within(form).getByLabelText('Rate, %')).toHaveValue('5')
    expect(within(form).getByLabelText('Note')).toHaveValue("RBI's change from 2026-12-05")
    expect(changes(sent)).toEqual([])
    await userEvent.click(within(form).getByRole('button', { name: 'Enter the rate' }))
    await confirmChange('Enter the repo rate 5% from 2026-12-05')
    await waitFor(() => expect(changes(sent)).toHaveLength(1))
    expect(changes(sent)[0]).toEqual({
      method: 'POST',
      path: RATES,
      csrf: 'the-csrf',
      body: { effective_from: '2026-12-05', rate_pct: '5', note: "RBI's change from 2026-12-05" },
    })
  })
  it('prefills the correction form for a row RBI disagrees with on its own date', async () => {
    page(state({ disagreements: [{ kind: 'same_date', effective_from: '2025-12-05', row_id: 7, row_ppb: 5.5 * PPB, rbi_ppb: 5.25 * PPB }] }))
    const panel = await screen.findByRole('region', { name: 'Disagreements with RBI' })
    await userEvent.click(within(panel).getByRole('button', { name: 'Correct this row' }))
    const form = screen.getByRole('form', { name: 'Correct a rate' })
    expect(within(form).getByLabelText('The row from')).toHaveValue('7')
    expect(within(form).getByLabelText('Corrected rate, %')).toHaveValue('5.25')
    expect(within(form).getByLabelText('Why')).toHaveValue("RBI's rate from 2025-12-05")
  })
  it('says what to do with a change RBI made outside the MPC dates, and enters nothing for it', async () => {
    const sent = page(state({ undated: [undated(null), { ...undated(3), change: { ...undated(3).change, rate_ppb: 7 * PPB } }] }))
    const panel = await screen.findByRole('region', { name: 'Undated changes' })
    const lines = within(panel).getAllByRole('listitem')
    expect(lines).toHaveLength(1)
    expect(lines[0]).toHaveTextContent(
      "RBI moved the rate to 6% between 2026-11-13 and 2026-11-20, outside the MPC dates. Enter it by hand from RBI's press release's date.",
    )
    expect(changes(sent)).toEqual([])
  })
  it('says an import is waiting and asks for no second one', async () => {
    page(state({ waiting: true }))
    const line = await screen.findByRole('region', { name: "RBI's figures" })
    expect(await within(line).findByText('An import is waiting')).toBeInTheDocument()
    expect(within(line).getByRole('button', { name: 'Import now' })).toBeDisabled()
  })
  it('says the figures agree when nothing differs', async () => {
    page(state())
    const panel = await screen.findByRole('region', { name: 'Disagreements with RBI' })
    expect(panel).toHaveTextContent("RBI's figures and the table agree")
    expect(screen.queryByRole('region', { name: 'Undated changes' })).not.toBeInTheDocument()
  })
})
describe('the rate import reminder', () => {
  it('tells the admin a failed import entered nothing', async () => {
    renderAt('/', { 'GET /api/v1/auth/me': me([{ kind: 'rate_import_failed', failed_ts: FINISHED_TS, error: 'no changes.json' }]) })
    const told = await screen.findByText(/The rate import failed/)
    expect(told.closest('[role="alert"]')).toHaveTextContent(
      'The rate import failed at 2026-12-07 17:30: no changes.json. No rate was entered.',
    )
    expect(within(told.closest('[role="alert"]') as HTMLElement).getByRole('link', { name: 'Open the repo rate' })).toHaveAttribute(
      'href',
      '/admin/rates',
    )
  })
})
