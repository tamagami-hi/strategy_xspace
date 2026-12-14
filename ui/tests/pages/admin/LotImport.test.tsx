import { screen, waitFor } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it } from 'vitest'
import { LotImport } from '../../../src/pages/admin/LotImport'
import { type Route, confirmChange, json, me, renderWithClient, serve, uploads } from './serve'

const IMPORT = '/api/v1/admin/lot-sizes/import'
const FILE = new File(['UNDERLYING,SYMBOL\n'], 'fo_mktlots.csv', { type: 'text/csv' })

function upload(reply: Route) {
  serve({ 'GET /api/v1/auth/me': me() })
  const received = uploads(IMPORT, reply)
  renderWithClient(<LotImport />)
  return received
}

async function send() {
  await userEvent.upload(screen.getByLabelText('NSE fo_mktlots.csv'), FILE)
  await userEvent.click(screen.getByRole('button', { name: 'Import the file' }))
  await confirmChange(/fo_mktlots\.csv.*unverified until verified/)
}

describe('LotImport', () => {
  it('sends the file itself with the CSRF header and says what it did', async () => {
    const received = upload(
      json({ symbols: 180, months: ['NOV-26', 'DEC-26'], inserted: 12, unchanged: 348, index_rows_left: 6 }),
    )
    await send()
    expect(await screen.findByRole('status')).toHaveTextContent(
      'Imported 180 symbols over NOV-26, DEC-26: 12 rows added, each unverified until verified, 348 unchanged, 6 index rows left out',
    )
    expect(received).toEqual([{ method: 'POST', csrf: 'the-csrf', body: FILE }])
  })

  it('says one symbol and one row in the singular', async () => {
    upload(json({ symbols: 1, months: ['NOV-26'], inserted: 1, unchanged: 0, index_rows_left: 1 }))
    await send()
    expect((await screen.findByRole('status')).textContent).toBe(
      'Imported 1 symbol over NOV-26: 1 row added, each unverified until verified, 0 unchanged, 1 index row left out',
    )
  })

  it('shows each conflict the server names and imports nothing', async () => {
    upload(
      json(
        {
          error: {
            code: 'conflict',
            message: "the file's stock lots conflict with existing rows; no lot was imported",
            details: [
              { underlying: 'RELIANCE', instrument_kind: 'stock_future', first_expiry: '2026-11-24', lot_size: 500, file_lot_size: 250 },
              { underlying: 'RELIANCE', instrument_kind: 'stock_option', first_expiry: '2026-11-24', lot_size: 500, file_lot_size: 250 },
            ],
          },
        },
        409,
      ),
    )
    await send()
    expect(await screen.findByText(/no lot was imported/)).toBeInTheDocument()
    expect(screen.getByText('RELIANCE from 2026-11-24: the table says 500, the file says 250')).toBeInTheDocument()
    expect(screen.getByText("RELIANCE's options from 2026-11-24: the table says 500, the file says 250")).toBeInTheDocument()
    expect(screen.queryByRole('status')).not.toBeInTheDocument()
  })

  it('shows the size refusal', async () => {
    upload(json({ error: { code: 'too_large', message: 'the CSV body exceeds 1 MiB' } }, 413))
    await send()
    expect(await screen.findByRole('alert')).toHaveTextContent('the CSV body exceeds 1 MiB')
  })

  it('offers the import only once a file is chosen', async () => {
    upload(json({}))
    expect(screen.getByRole('button', { name: 'Import the file' })).toBeDisabled()
    await userEvent.upload(screen.getByLabelText('NSE fo_mktlots.csv'), FILE)
    await waitFor(() => expect(screen.getByRole('button', { name: 'Import the file' })).toBeEnabled())
  })
})
