import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'
import { json } from '../pages/admin/serve'
import { bookOf, leg, simRoutes, simulate } from './page'

vi.mock('lightweight-charts', async () => (await import('../replay/lightweightCharts')).fakeCharts())

const EXPORTED = {
  format: 'ssp-manual-book',
  version: 1,
  underlying: 'NIFTY',
  date: '2026-10-29',
  ts: 0,
  legs: [{ instrument: { kind: 'CE', expiry: '2026-11-03', strike_paise: 2_500_000 }, side: 'sell', lots: 1, entry_paise: 10_170, entry_ts: 0, exits: [] }],
}

async function showPositions() {
  await userEvent.click(screen.getByRole('tab', { name: 'Positions' }))
}

describe('the simulator book as a file', () => {
  it('exports the book as the server writes it, named by its underlying and day', async () => {
    const made = vi.fn((_blob: Blob) => 'blob:book')
    vi.stubGlobal('URL', Object.assign(URL, { createObjectURL: made, revokeObjectURL: vi.fn() }))
    const clicked = vi.spyOn(HTMLAnchorElement.prototype, 'click').mockImplementation(() => undefined)
    const { sent } = await simulate(simRoutes({ 'GET /api/v1/replays/r1/book?format=json': json(EXPORTED) }))
    await showPositions()
    await userEvent.click(screen.getByRole('button', { name: 'Export' }))
    await waitFor(() => expect(clicked).toHaveBeenCalled())
    expect(sent.some((each) => each.path === '/api/v1/replays/r1/book?format=json')).toBe(true)
    expect(JSON.parse(await made.mock.calls[0][0].text())).toEqual(EXPORTED)
    expect((clicked.mock.contexts[0] as HTMLAnchorElement).download).toBe('book-NIFTY-2026-10-29.json')
    clicked.mockRestore()
  })

  it('imports a book file, and lists its legs', async () => {
    const { sent } = await simulate(simRoutes({ 'POST /api/v1/replays/r1/book': json(bookOf(0, [leg()])) }))
    await showPositions()
    const file = new File([JSON.stringify(EXPORTED)], 'book-NIFTY-2026-10-29.json', { type: 'application/json' })
    await userEvent.upload(screen.getByLabelText('Import a book'), file)
    await waitFor(() => expect(sent.filter((each) => each.path === '/api/v1/replays/r1/book' && each.method === 'POST').map((each) => each.body)).toEqual([EXPORTED]))
    expect(await within(screen.getByRole('table', { name: 'Legs' })).findByRole('row', { name: /25,000 CE/ })).toBeInTheDocument()
  })

  it('says why a book was refused, and imports nothing', async () => {
    const refused = json({ error: { code: 'book_refused', message: 'the book is BANKNIFTY’s and the replay is NIFTY’s' } }, 422)
    await simulate(simRoutes({ 'POST /api/v1/replays/r1/book': refused }))
    await showPositions()
    const file = new File([JSON.stringify(EXPORTED)], 'book.json', { type: 'application/json' })
    await userEvent.upload(screen.getByLabelText('Import a book'), file)
    expect(await screen.findByRole('alert')).toHaveTextContent('the book is BANKNIFTY’s and the replay is NIFTY’s')
    expect(screen.getByText('No leg placed yet')).toBeInTheDocument()
  })

  it('says a file that is not JSON cannot be read', async () => {
    await simulate()
    await showPositions()
    await userEvent.upload(screen.getByLabelText('Import a book'), new File(['not json'], 'book.json', { type: 'application/json' }))
    expect(await screen.findByRole('alert')).toHaveTextContent('book.json is not a book exported here: it is not JSON')
  })
})
