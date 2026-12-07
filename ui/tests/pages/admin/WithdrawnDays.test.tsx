import { fireEvent, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it } from 'vitest'
import { renderAt } from '../../support/routed'
import { AT, MARKET, overview } from './marketFixture'
import { changes, confirmChange, json } from './serve'

const WITHDRAWN = '/api/v1/admin/market/withdrawn'
const listed = [
  { date: '2026-11-24', source: 'INDICES/BANKEX', reason: 'SRC-9: a holiday' },
  { date: '2026-11-24', source: 'INDICES/NIFTY', reason: 'SRC-9: a holiday' },
]

function withRegistry(registry: object) {
  return json({ ...overview, registry: { ...overview.registry, ...registry } })
}

async function fill(from: string, to: string, reason: string, source?: string) {
  fireEvent.change(await screen.findByLabelText('From'), { target: { value: from } })
  fireEvent.change(screen.getByLabelText('To'), { target: { value: to } })
  if (source) {
    await userEvent.selectOptions(screen.getByLabelText('Source'), source)
  }
  await userEvent.type(screen.getByLabelText('Reason'), reason)
  await userEvent.click(screen.getByRole('button', { name: 'List as withdrawn' }))
}

describe('withdrawn source-days', () => {
  it('lists each withdrawn source-day with its reason', async () => {
    renderAt('/admin/market', { [MARKET]: withRegistry({ withdrawn: listed }) })
    const panel = await screen.findByRole('group', { name: 'Withdrawn source-days' })
    const row = within(panel).getByRole('cell', { name: 'INDICES/BANKEX' }).closest('tr') as HTMLElement
    expect(within(row).getByText('2026-11-24')).toBeInTheDocument()
    expect(within(row).getByText('SRC-9: a holiday')).toBeInTheDocument()
    expect(within(panel).getAllByRole('row')).toHaveLength(3)
  })

  it('says when no source-day is withdrawn', async () => {
    renderAt('/admin/market', { [MARKET]: json(overview) })
    const panel = await screen.findByRole('group', { name: 'Withdrawn source-days' })
    expect(panel).toHaveTextContent('No source-day is withdrawn')
  })

  it('says plainly when the list cannot be read', async () => {
    const problem = 'the withdrawn list /app/data/registry/withdrawn.v1.json does not parse'
    renderAt('/admin/market', { [MARKET]: withRegistry({ withdrawn: null, withdrawn_problem: problem }) })
    expect(await screen.findByRole('alert')).toHaveTextContent(`The withdrawn list cannot be read: ${problem}`)
  })

  it('says how many source-days the last rebuild check took as withdrawn', async () => {
    const rebuild = { reproduced: true, source_days: 508, keys: 12614, withdrawn: 8, difference: null, finished_ts: AT }
    renderAt('/admin/market', { [MARKET]: withRegistry({ last_rebuild: rebuild }) })
    const registry = await screen.findByRole('group', { name: 'Registry' })
    expect(registry).toHaveTextContent('reproduced 12,614 keys over 508 source-days, 8 taken as withdrawn')
  })

  it('lists every source of a date after naming what it does', async () => {
    const { sent } = renderAt('/admin/market', {
      [MARKET]: json(overview),
      [`POST ${WITHDRAWN}`]: json({ listed: 8, withdrawn: listed }),
    })
    await fill('2026-11-24', '2026-11-24', 'SRC-9: a holiday')
    expect(changes(sent)).toEqual([])
    await confirmChange(/every source from 2026-11-24 to 2026-11-24.*rebuild check takes their records as given/)
    expect(await screen.findByRole('status')).toHaveTextContent('8 source-days listed as withdrawn')
    await waitFor(() => expect(changes(sent)).toHaveLength(1))
    expect(changes(sent)[0]).toEqual({
      method: 'POST',
      path: WITHDRAWN,
      csrf: 'the-csrf',
      body: { from: '2026-11-24', to: '2026-11-24', reason: 'SRC-9: a holiday' },
    })
  })

  it('lists one source when one is chosen', async () => {
    const { sent } = renderAt('/admin/market', {
      [MARKET]: json(overview),
      [`POST ${WITHDRAWN}`]: json({ listed: 1, withdrawn: listed }),
    })
    await fill('2026-07-23', '2026-08-31', 'SRC-7', 'INDICES/NIFTY')
    await confirmChange(/INDICES\/NIFTY from 2026-07-23 to 2026-08-31/)
    expect(await screen.findByRole('status')).toHaveTextContent('1 source-day listed as withdrawn')
    expect(changes(sent)[0].body).toEqual({ from: '2026-07-23', to: '2026-08-31', source: 'INDICES/NIFTY', reason: 'SRC-7' })
  })

  it('shows the refusal of a withdrawal', async () => {
    const refusal = { error: { code: 'validation_failed', message: 'the registry holds no source-day of any source' } }
    renderAt('/admin/market', { [MARKET]: json(overview), [`POST ${WITHDRAWN}`]: json(refusal, 400) })
    await fill('2026-12-25', '2026-12-25', 'no such day')
    await confirmChange('every source')
    expect(await screen.findByRole('alert')).toHaveTextContent('the registry holds no source-day of any source')
  })
})
