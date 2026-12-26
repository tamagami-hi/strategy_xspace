import { render, screen, within } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import type { RateCheck } from '../../../src/api/types/admin'
import { AdminRatesPage } from '../../../src/pages/admin/AdminRatesPage'
import { RateAnswer } from '../../../src/pages/admin/RateAnswer'
import { DECEMBER, PPB, READ_TS, check, importState } from './rateFixture'
import { json, me, renderWithClient, serve } from './serve'

const NEWER = { id: 9, effective_from: '2026-12-21', rate_ppb: 6.25 * PPB }
const week = (rbi: number, row: typeof DECEMBER | null) => ({ week_ended: '2026-12-18', rbi_ppb: rbi * PPB, row, read_ts: READ_TS })

function lines(of: RateCheck) {
  const { unmount } = render(<RateAnswer check={of} />)
  const answer = screen.getByRole('region', { name: 'The rate in force' })
  const said = {
    lines: [...answer.querySelectorAll('p')].map((each) => each.textContent),
    alert: within(answer).queryByRole('alert')?.textContent ?? null,
    look: answer.className,
  }
  unmount()
  return said
}

describe('the answer at the top of Admin, Repo rate', () => {
  it("says the rate in force and that RBI's figures say the same", () => {
    const said = lines(check())
    expect(said.lines).toEqual([
      'In force: 6.00% since 2026-12-04.',
      "Checked: RBI's figures for the week ended 2026-12-18 say the same (read 2026-12-26 21:00).",
    ])
    expect(said.alert).toBeNull()
  })

  it('alerts when they differ, naming both figures and the week', () => {
    const said = lines(check({ answer: 'different', week: week(5.75, DECEMBER) }))
    expect(said.lines).toEqual([
      'In force: 6.00% since 2026-12-04.',
      "Different: for the week ended 2026-12-18 RBI's figures say 5.75% and this table says 6.00% (read 2026-12-26 21:00). The disagreements below name the row to correct or enter.",
    ])
    expect(said.alert).toBe(said.lines[1])
  })

  it('says a week the table has no rate for differs too', () => {
    const said = lines(check({ answer: 'different', in_force: NEWER, week: week(5.75, null) }))
    expect(said.alert).toContain("for the week ended 2026-12-18 RBI's figures say 5.75% and this table has no rate")
  })

  it('says nothing is checked before a week is read, and calls it no fault', () => {
    const said = lines(check({ answer: 'not_checked', week: null }))
    expect(said.lines).toEqual(['In force: 6.00% since 2026-12-04.', "Not checked yet: no week of RBI's figures has been read."])
    expect(said.alert).toBeNull()
  })

  it("alerts when no rate is in force, with RBI's own figure when one is read", () => {
    const missing = 'No repo rate is in force today, so IV and Greeks are unknown. Enter a rate below.'
    const unread = lines(check({ answer: 'no_rate', in_force: null, week: null }))
    expect(unread.lines).toEqual([missing])
    expect(unread.alert).toBe(missing)
    const read = lines(check({ answer: 'no_rate', in_force: null, week: week(6, null) }))
    expect(read.lines).toEqual([missing, "RBI's figures for the week ended 2026-12-18 say 6.00% (read 2026-12-26 21:00)."])
  })

  it("compares the rate of the week read, and says RBI's figures do not reach a later one yet", () => {
    const reach = "RBI's weekly figures do not reach the rate from 2026-12-21 yet."
    const same = lines(check({ in_force: NEWER }))
    expect(same.lines).toEqual([
      'In force: 6.25% since 2026-12-21.',
      "Checked: RBI's figures for the week ended 2026-12-18 say the same as the rate in force then, 6.00% (read 2026-12-26 21:00).",
      reach,
    ])
    expect(lines(check({ answer: 'different', in_force: NEWER, week: week(5.75, DECEMBER) })).lines[2]).toBe(reach)
  })

  it('gives each of the four its own look', () => {
    const looks = (['same', 'different', 'not_checked', 'no_rate'] as const).map((answer) => {
      const in_force = answer === 'no_rate' ? null : DECEMBER
      return lines(check({ answer, in_force, week: answer === 'not_checked' ? null : week(6, in_force) })).look
    })
    expect(new Set(looks).size).toBe(4)
  })

  it('stands before everything else on the page', async () => {
    serve({
      'GET /api/v1/auth/me': me(),
      'GET /api/v1/admin/risk-free-rates': json({ items: [] }),
      'GET /api/v1/admin/rates/import': json(importState()),
    })
    renderWithClient(<AdminRatesPage />)
    const answer = await screen.findByRole('region', { name: 'The rate in force' })
    expect(answer).toHaveTextContent('In force: 6.00% since 2026-12-04.')
    const page = screen.getByRole('region', { name: 'Risk-free rate' })
    expect(page.firstElementChild).toBe(answer)
  })
})
