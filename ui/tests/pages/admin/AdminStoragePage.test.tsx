import { fireEvent, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it } from 'vitest'
import { renderAt } from '../../support/routed'
import { type Route, changes, confirmChange, json } from './serve'

const STORAGE = '/api/v1/admin/storage'
const BUDGET = `${STORAGE}/budget`
const TRANSCODE = '/api/v1/admin/store/transcode'
const EVICT = '/api/v1/admin/store/evict'
const GIB = 1024 ** 3
const AT = 1_793_449_800_000
const day = (date: string, gib: number) => ({ date, bytes: gib * GIB, last_replayed_ts: AT })
const memory = {
  current_bytes: null,
  current_unknown: 'no_container_cgroup',
  peak_bytes: null,
  peak_unknown: 'no_container_cgroup',
  allocator: 'system',
  allocated_bytes: null,
  resident_bytes: null,
  allocator_unknown: null,
}
const overview = {
  store: {
    configured: true,
    budget_gib: 800,
    used_bytes: 7 * GIB,
    stored_days: 2,
    days: [day('2026-10-29', 3), day('2026-10-30', 4)],
  },
  disks: [
    { path: '/app/data', free_bytes: 40 * GIB, total_bytes: 100 * GIB },
    { path: '/srv/backup', free_bytes: null, total_bytes: null },
  ],
  memory,
}
const unconfigured = {
  store: { configured: false, budget_gib: null, used_bytes: 0, stored_days: 0, days: [] },
  disks: [],
  memory,
}

function open(routes: Record<string, Route> = {}, body: unknown = overview) {
  return renderAt('/admin/storage', { [`GET ${STORAGE}`]: json(body), ...routes })
}

async function typeBudget(gib: string) {
  const field = await screen.findByLabelText('Budget, GiB')
  await userEvent.clear(field)
  await userEvent.type(field, gib)
  await userEvent.click(screen.getByRole('button', { name: 'Set the budget' }))
}

async function range(from: string, to: string) {
  fireEvent.change(await screen.findByLabelText('From'), { target: { value: from } })
  fireEvent.change(screen.getByLabelText('To'), { target: { value: to } })
  await userEvent.click(screen.getByRole('button', { name: 'Transcode the days' }))
}

describe('AdminStoragePage', () => {
  it('shows the budget, what is used and the days stored', async () => {
    open()
    expect(await screen.findByText('2 days stored, 7.00 GiB of 800 GiB')).toBeInTheDocument()
    const row = screen.getByRole('cell', { name: '2026-10-30' }).closest('tr') as HTMLElement
    expect(within(row).getByText('4.00 GiB')).toBeInTheDocument()
    expect(within(row).getByText('2026-10-31 18:00')).toBeInTheDocument()
  })

  it('shows each disk, and leaves one that was not measured unknown rather than zero', async () => {
    open()
    const measured = (await screen.findByRole('cell', { name: '/app/data' })).closest('tr') as HTMLElement
    expect(within(measured).getByText('40.00 GiB')).toBeInTheDocument()
    expect(within(measured).getByText('100.00 GiB')).toBeInTheDocument()
    const unknown = screen.getByRole('cell', { name: '/srv/backup' }).closest('tr') as HTMLElement
    expect(within(unknown).getAllByText('not measured')).toHaveLength(2)
  })

  it('invents no budget: with none it says so and holds the transcode back, saying why', async () => {
    open({}, unconfigured)
    expect(await screen.findByText(/No budget is set: every day replays from the archive/)).toBeInTheDocument()
    expect(screen.getByLabelText('Budget, GiB')).toHaveValue('')
    expect(screen.getByRole('button', { name: 'Transcode the days' })).toBeDisabled()
    expect(screen.getByText('A transcode needs a configured store.')).toBeInTheDocument()
  })

  it('says when the store has a budget but no folder', async () => {
    open({}, { ...unconfigured, store: { ...unconfigured.store, budget_gib: 800 } })
    expect(await screen.findByText(/The store's folder is not configured/)).toBeInTheDocument()
  })

  it('raises the budget, naming the change', async () => {
    const { sent } = open({
      [`PUT ${BUDGET}`]: json({ used_bytes: 7 * GIB, evicted: [], pinned: [], cache_budget_gib: 900 }),
    })
    await typeBudget('900')
    expect(changes(sent)).toEqual([])
    await confirmChange("Change the store's budget from 800 GiB to 900 GiB.")
    expect(await screen.findByRole('status')).toHaveTextContent('The budget is 900 GiB: 7.00 GiB used')
    expect(changes(sent)).toEqual([{ method: 'PUT', path: BUDGET, csrf: 'the-csrf', body: { cache_budget_gib: 900 } }])
  })

  it('warns that lowering evicts at once, and names what went and what stayed', async () => {
    open({
      [`PUT ${BUDGET}`]: json({
        used_bytes: 4 * GIB,
        evicted: ['2026-10-29'],
        pinned: ['2026-10-30'],
        cache_budget_gib: 3,
      }),
    })
    await typeBudget('3')
    await confirmChange(/Days are evicted at once, least recently replayed first/)
    expect(await screen.findByRole('status')).toHaveTextContent(
      'The budget is 3 GiB: 4.00 GiB used, evicted 2026-10-29, kept while in use 2026-10-30',
    )
  })

  it('keeps saying what a new budget evicted after the page reads the budget back', async () => {
    let budget = 800
    const { sent } = open({
      [`GET ${STORAGE}`]: () => Response.json({ ...overview, store: { ...overview.store, budget_gib: budget } }),
      [`PUT ${BUDGET}`]: () => {
        budget = 3
        return Response.json({ used_bytes: 3 * GIB, evicted: ['2026-10-30'], pinned: [], cache_budget_gib: 3 })
      },
    })
    await typeBudget('3')
    await confirmChange('3 GiB')
    await waitFor(() => expect(sent.filter((each) => each.path === STORAGE)).toHaveLength(2))
    await screen.findByText('2 days stored, 7.00 GiB of 3 GiB')
    expect(screen.getByRole('status')).toHaveTextContent('evicted 2026-10-30')
    expect(screen.getByLabelText('Budget, GiB')).toHaveValue('3')
  })

  it('sets a first budget with nothing to name it from', async () => {
    const { sent } = open(
      { [`PUT ${BUDGET}`]: json({ used_bytes: 0, evicted: [], pinned: [], cache_budget_gib: 500 }) },
      unconfigured,
    )
    await typeBudget('500')
    await confirmChange("Set the store's budget to 500 GiB.")
    await waitFor(() => expect(changes(sent)).toHaveLength(1))
    expect(changes(sent)[0].body).toEqual({ cache_budget_gib: 500 })
  })

  it('takes a budget of 0, which empties the store, but never a word', async () => {
    const { sent } = open()
    await typeBudget('lots')
    expect(screen.queryByRole('alertdialog')).not.toBeInTheDocument()
    expect(changes(sent)).toEqual([])
    await typeBudget('0')
    await confirmChange(/from 800 GiB to 0 GiB.*evicted at once/)
  })

  it('shows the refusal of a budget with no store folder', async () => {
    open({
      [`PUT ${BUDGET}`]: json({ error: { code: 'unconfigured', message: 'SSP_CACHE_DIR is unset, so nothing is stored' } }, 422),
    })
    await typeBudget('900')
    await confirmChange('900 GiB')
    expect(await screen.findByRole('alert')).toHaveTextContent('SSP_CACHE_DIR is unset, so nothing is stored')
  })

  it('asks for a transcode by range alone and says how many days wait', async () => {
    const { sent } = open({ [`POST ${TRANSCODE}`]: json({ job_id: 'j1', days: 12 }, 202) })
    await range('2026-10-01', '2026-10-15')
    expect(changes(sent)).toEqual([])
    await confirmChange(/every archived day from 2026-10-01 to 2026-10-15.*held while the session is open/)
    expect(await screen.findByRole('status')).toHaveTextContent('The transcode of 12 days is queued')
    expect(changes(sent)).toEqual([
      { method: 'POST', path: TRANSCODE, csrf: 'the-csrf', body: { from: '2026-10-01', to: '2026-10-15' } },
    ])
  })

  it('shows the refusal of a range the archive does not hold', async () => {
    open({
      [`POST ${TRANSCODE}`]: json(
        {
          error: {
            code: 'validation_failed',
            message: 'the request is refused',
            details: [{ path: 'from', problem: 'the archive holds no day in the range' }],
          },
        },
        400,
      ),
    })
    await range('2020-01-01', '2020-01-02')
    await confirmChange('2020-01-01')
    expect(await screen.findByText('from: the archive holds no day in the range')).toBeInTheDocument()
  })

  it('evicts the days chosen, naming them, and says what stayed', async () => {
    const { sent } = open({
      [`POST ${EVICT}`]: json({ used_bytes: 4 * GIB, evicted: ['2026-10-29'], pinned: ['2026-10-30'] }),
    })
    const evict = await screen.findByRole('button', { name: 'Evict the chosen days' })
    expect(evict).toBeDisabled()
    await userEvent.click(screen.getByRole('checkbox', { name: 'Choose 2026-10-29' }))
    await userEvent.click(screen.getByRole('checkbox', { name: 'Choose 2026-10-30' }))
    await userEvent.click(evict)
    expect(changes(sent)).toEqual([])
    await confirmChange(/Evict 2026-10-29, 2026-10-30 from the store/)
    expect(await screen.findByRole('status')).toHaveTextContent(
      'Done: 4.00 GiB used, evicted 2026-10-29, kept while in use 2026-10-30',
    )
    expect(changes(sent)).toEqual([
      { method: 'POST', path: EVICT, csrf: 'the-csrf', body: { dates: ['2026-10-29', '2026-10-30'] } },
    ])
    await waitFor(() => expect(screen.getByRole('checkbox', { name: 'Choose 2026-10-29' })).not.toBeChecked())
  })

  it('drops a day from the choice when it is unticked', async () => {
    const { sent } = open({ [`POST ${EVICT}`]: json({ used_bytes: 0, evicted: [], pinned: [] }) })
    const first = await screen.findByRole('checkbox', { name: 'Choose 2026-10-29' })
    await userEvent.click(first)
    await userEvent.click(screen.getByRole('checkbox', { name: 'Choose 2026-10-30' }))
    await userEvent.click(first)
    await userEvent.click(screen.getByRole('button', { name: 'Evict the chosen days' }))
    await confirmChange('Evict 2026-10-30 from the store')
    await waitFor(() => expect(changes(sent)).toHaveLength(1))
    expect(changes(sent)[0].body).toEqual({ dates: ['2026-10-30'] })
  })

  it('says when nothing is stored', async () => {
    open({}, { ...overview, store: { ...overview.store, used_bytes: 0, stored_days: 0, days: [] } })
    expect(await screen.findByText('No day is stored')).toBeInTheDocument()
  })

  it('links to the storage of each user', async () => {
    open()
    expect(await screen.findByRole('link', { name: 'Storage per user' })).toHaveAttribute('href', '/admin/usage')
  })

  it('shows why the page could not be read', async () => {
    renderAt('/admin/storage', { [`GET ${STORAGE}`]: json({ error: { code: 'internal', message: 'no disks' } }, 500) })
    expect(await screen.findByRole('alert')).toHaveTextContent('no disks')
  })
})
