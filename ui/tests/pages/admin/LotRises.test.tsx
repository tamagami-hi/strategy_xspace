import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it } from 'vitest'
import type { LotRise, LotRises } from '../../../src/api/types/lotRises'
import { AdminStockSplitsPage } from '../../../src/pages/admin/AdminStockSplitsPage'
import { type Route, changes, confirmChange, json, me, renderWithClient, serve } from './serve'

const RISES = '/api/v1/admin/lot-rises'
const SPLITS = '/api/v1/admin/stock-splits'
const TECHM: LotRise = { symbol: 'TECHM', day: '2026-11-27', first_day: '2026-11-30', was: 600, lot: 640 }
const DLF: LotRise = { symbol: 'DLF', day: '2026-11-27', first_day: null, was: 1_000, lot: 1_300 }
const TITLE = 'Lots that rose, not yet explained'

function rendered(rises: () => LotRises, routes: Record<string, Route> = {}) {
  const sent = serve({
    'GET /api/v1/auth/me': me(),
    [`GET ${SPLITS}`]: json({ items: [] }),
    [`GET ${RISES}`]: () => Response.json(rises()),
    ...routes,
  })
  renderWithClient(<AdminStockSplitsPage />)
  return sent
}

async function table() {
  return within(await screen.findByRole('table', { name: TITLE }))
}

function reads(sent: { method: string; path: string }[], path: string) {
  return sent.filter((each) => each.method === 'GET' && each.path === path).length
}

describe('the lots that rose', () => {
  it('stand on the page with their day, stock and lots', async () => {
    rendered(() => ({ looked: true, items: [TECHM, DLF] }))
    const rows = (await table()).getAllByRole('row').slice(1)
    expect(rows.map((row) => within(row).getAllByRole('cell').slice(0, 4).map((cell) => cell.textContent))).toEqual([
      ['2026-11-27', 'TECHM', '600', '640'],
      ['2026-11-27', 'DLF', '1,000', '1,300'],
    ])
  })

  it('fill the form with the stock and its first day, ready for the kind', async () => {
    rendered(() => ({ looked: true, items: [TECHM, DLF] }))
    await userEvent.click((await table()).getByRole('button', { name: 'Enter a row for TECHM 2026-11-27' }))
    expect(screen.getByLabelText('Stock')).toHaveValue('TECHM')
    expect(screen.getByLabelText('First day at the new price')).toHaveValue('2026-11-30')
    await waitFor(() => expect(screen.getByLabelText('Kind')).toHaveFocus())
    expect(screen.getByLabelText('Kind')).toHaveValue('')
    await userEvent.selectOptions(screen.getByLabelText('Kind'), 'rights issue')
    expect(screen.getByLabelText('Factor')).toBeInTheDocument()
    expect(screen.getByLabelText('Stock')).toHaveValue('TECHM')
    await userEvent.click((await table()).getByRole('button', { name: 'Enter a row for DLF 2026-11-27' }))
    expect(screen.getByLabelText('Stock')).toHaveValue('DLF')
    expect(screen.getByLabelText('First day at the new price')).toHaveValue('')
    await waitFor(() => expect(screen.getByLabelText('First day at the new price')).toHaveFocus())
  })

  it('are put away one by one once it is confirmed, and leave the page', async () => {
    let items = [TECHM, DLF]
    const sent = rendered(() => ({ looked: true, items }), {
      [`POST ${RISES}/put-away`]: () => {
        items = [DLF]
        return new Response(null, { status: 204 })
      },
    })
    await userEvent.click((await table()).getByRole('button', { name: 'Not a split, rights issue or demerger: TECHM 2026-11-27' }))
    expect(changes(sent)).toEqual([])
    await confirmChange(
      "Put away the rise of TECHM's lot from 600 to 640 in NSE's file of 2026-11-27: it was no split, bonus, rights issue or demerger. The notifications name it no more.",
    )
    await waitFor(() => expect(changes(sent)).toHaveLength(1))
    expect(changes(sent)[0]).toEqual({
      method: 'POST',
      path: `${RISES}/put-away`,
      csrf: 'the-csrf',
      body: { symbol: 'TECHM', day: '2026-11-27' },
    })
    await waitFor(async () => expect((await table()).queryByText('TECHM')).not.toBeInTheDocument())
    expect((await table()).getByText('DLF')).toBeInTheDocument()
  })

  it('say why one was not put away, and are read again', async () => {
    const sent = rendered(() => ({ looked: true, items: [TECHM] }), {
      [`POST ${RISES}/put-away`]: json({ error: { code: 'conflict', message: 'read the list again' } }, 409),
    })
    await userEvent.click((await table()).getByRole('button', { name: /^Not a split/ }))
    const before = reads(sent, RISES)
    await confirmChange("Put away the rise of TECHM's lot")
    expect(await screen.findByRole('alert')).toHaveTextContent('read the list again')
    await waitFor(() => expect(reads(sent, RISES)).toBe(before + 1))
  })

  it('take no room when there is none', async () => {
    const sent = rendered(() => ({ looked: true, items: [] }))
    await screen.findByText(/No split or bonus is entered/)
    await waitFor(() => expect(reads(sent, RISES)).toBe(1))
    expect(screen.queryByText(TITLE)).not.toBeInTheDocument()
  })

  it('are not known before the files are looked through, and the page says so', async () => {
    rendered(() => ({ looked: false, items: [] }))
    expect(await screen.findByText(/^NSE's files are not looked through yet/)).toBeInTheDocument()
    expect(screen.getByRole('heading', { name: TITLE })).toBeInTheDocument()
  })
})
