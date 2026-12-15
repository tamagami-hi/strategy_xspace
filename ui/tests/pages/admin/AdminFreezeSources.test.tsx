import { screen, within } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import { AdminFreezesPage } from '../../../src/pages/admin/AdminCostsPage'
import { json, me, renderWithClient, serve } from './serve'

const FREEZES = '/api/v1/admin/freeze-quantities'
const row = (id: number, underlying: string, source: string) => ({
  id,
  underlying,
  instrument_kind: 'index_option',
  freeze_qty: 1800,
  effective_from: '2026-12-14',
  source,
  verified: true,
  verified_ts: null,
  note: '',
})

describe('AdminFreezesPage: where each row came from', () => {
  it('says an imported row names NSE\'s file and a row entered by hand is never changed by the import', async () => {
    serve({
      'GET /api/v1/auth/me': me(),
      [`GET ${FREEZES}`]: json({
        items: [
          row(1, 'NIFTY', 'nse NSE_FO_contract_14122026.csv.gz 2026-12-14'),
          row(2, 'BANKNIFTY', 'entered by admin'),
        ],
      }),
    })
    renderWithClient(<AdminFreezesPage />)
    const imported = (await screen.findByText('NIFTY')).closest('tr') as HTMLElement
    expect(within(imported).getByText('nse NSE_FO_contract_14122026.csv.gz 2026-12-14')).toBeInTheDocument()
    const byHand = screen.getByText('BANKNIFTY').closest('tr') as HTMLElement
    expect(within(byHand).getByText('entered by admin')).toBeInTheDocument()
    expect(
      screen.getByText(/Rows read from NSE's contract file name the file in Source; a row entered here names who entered it, and the import never changes it\./),
    ).toBeInTheDocument()
  })
})
