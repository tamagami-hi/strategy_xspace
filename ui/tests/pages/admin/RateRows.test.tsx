import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it } from 'vitest'
import type { RateRow } from '../../../src/api/types'
import type { RateImportState } from '../../../src/api/types/admin'
import { AdminRatesPage } from '../../../src/pages/admin/AdminRatesPage'
import { PPB, importState } from './rateFixture'
import { changes, confirmChange, json, me, renderWithClient, serve } from './serve'

const RATES = '/api/v1/admin/risk-free-rates'
const IMPORT = '/api/v1/admin/rates/import'
const ADMIN = { id: 'u1', username: 'admin' }
const IMPORTED = '2026-12-04'
const OWN = '2025-12-05'

const row = (id: number, from: string, source: RateRow['source'], verified = false): RateRow => ({
  id,
  effective_from: from,
  rate_pct: '6.00',
  rate_ppb: 6 * PPB,
  source,
  entered_by: source === 'admin' ? ADMIN : null,
  entered_ts: 0,
  verified: verified ? { by: ADMIN, ts: 0 } : null,
  evidence: null,
  note: null,
})

function page(state: RateImportState | null, verified = false) {
  let done = verified
  const rows = () => [row(7, IMPORTED, 'rbi_import', done), row(3, OWN, 'admin', done)]
  const verify = (id: number) => () => {
    done = true
    return Response.json(rows().find((each) => each.id === id))
  }
  const sent = serve({
    'GET /api/v1/auth/me': me(),
    [`GET ${RATES}`]: () => Response.json({ items: rows() }),
    ...(state === null ? {} : { [`GET ${IMPORT}`]: json(state) }),
    [`POST ${RATES}/7/verify`]: verify(7),
    [`POST ${RATES}/3/verify`]: verify(3),
  })
  renderWithClient(<AdminRatesPage />)
  return sent
}

async function standing(from: string) {
  const table = await screen.findByRole('table', { name: 'The RBI repo rate' })
  const cells = within((await within(table).findByText(from)).closest('tr') as HTMLElement).getAllByRole('cell')
  const button = within(cells[3]).queryByRole('button')
  return { text: (cells[3].textContent ?? '').replace('Verify', '').trim(), button }
}

describe('where each rate stands', () => {
  it("says a row agrees with RBI's figures, and leaves a Verify button only where the import entered it", async () => {
    page(importState({ agree: [7, 3] }))
    const imported = await standing(IMPORTED)
    expect(imported.text).toBe("Agrees with RBI's figures")
    expect(imported.button).toHaveAccessibleName(`Verify the rate from ${IMPORTED}`)
    const own = await standing(OWN)
    expect(own.text).toBe("Agrees with RBI's figures")
    expect(own.button).toBeNull()
  })

  it('says a row nobody and nothing has looked at is not checked, whoever entered it, and can be verified', async () => {
    page(importState())
    for (const from of [IMPORTED, OWN]) {
      const found = await standing(from)
      expect(found.text).toBe('Not checked')
      expect(found.button).toHaveAccessibleName(`Verify the rate from ${from}`)
    }
  })

  it("verifies the admin's own row", async () => {
    const sent = page(importState())
    await userEvent.click((await standing(OWN)).button as HTMLElement)
    await confirmChange('Verify the repo rate 6.00% from 2025-12-05: you have checked it yourself against what RBI announced.')
    await waitFor(async () => expect((await standing(OWN)).text).toBe('Verified by admin'))
    expect((await standing(OWN)).button).toBeNull()
    expect(changes(sent)).toEqual([{ method: 'POST', path: `${RATES}/3/verify`, csrf: 'the-csrf', body: {} }])
  })

  it('verifies an imported row that agrees, and then says both', async () => {
    const sent = page(importState({ agree: [7] }))
    await userEvent.click((await standing(IMPORTED)).button as HTMLElement)
    await confirmChange('Verify the repo rate 6.00% from 2026-12-04')
    await waitFor(async () => expect((await standing(IMPORTED)).text).toBe("Agrees with RBI's figures. Verified by admin"))
    expect((await standing(IMPORTED)).button).toBeNull()
    expect(changes(sent)[0].path).toBe(`${RATES}/7/verify`)
  })

  it("says a row RBI's figures contradict on its own date differs, never that it is not checked", async () => {
    const found = { kind: 'same_date' as const, effective_from: OWN, row_id: 3, row_ppb: 6 * PPB, rbi_ppb: 5.25 * PPB }
    page(importState({ agree: [7], disagreements: [found], open: 1 }))
    expect((await standing(OWN)).text).toBe("Differs from RBI's figures")
    expect((await standing(IMPORTED)).text).toBe("Agrees with RBI's figures")
  })

  it('claims nothing about a row while the import could not be read', async () => {
    page(null)
    expect((await standing(OWN)).text).toBe('')
  })
})
