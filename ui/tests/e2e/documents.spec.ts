import { expect, test } from '@playwright/test'
import { type Draft, type LegDraft, leg, straddle, toDocument } from '../../src/builder/draft'
import { csrfOf, signedInAsAdmin } from './support'

const LEG_STRIKES: Partial<LegDraft>[] = [
  { strike: 'ATM' },
  { strike: 'ITM', steps: '3' },
  { strike: 'OTM', steps: '20' },
  { strike: 'offset', offset: '-2' },
  { strike: 'premium_range', premiumFrom: '90.5', premiumTo: '110' },
  { strike: 'closest_premium', premiumRupees: '102.25' },
  { strike: 'premium_gte', premiumRupees: '50' },
  { strike: 'premium_lte', premiumRupees: '50' },
  { strike: 'straddle_width', widthMultiplier: '0.5', widthDirection: 'down' },
  { strike: 'closest_delta', delta: '0.25' },
  { strike: 'delta_range', deltaFrom: '0.2', deltaTo: '0.3' },
  { strike: 'exact', strikeRupees: '25000' },
  { strike: 'chain', chainMode: 'offset', offset: '2', pickedOn: '2026-10-29T09:20:00' },
  { strike: 'chain', chainMode: 'exact', strikeRupees: '25000', pickedOn: '2026-10-29T09:20:00' },
]

function withLeg(patch: Partial<LegDraft>): Draft {
  return { ...straddle(), legs: [{ ...leg('only', 'CE'), ...patch }] }
}

const WAITING_FOR_A_LATER_MILESTONE = /\bB\d+\b/

test('the server reads every strike rule the builder writes, or says which milestone builds it', async ({ page }) => {
  await signedInAsAdmin(page)
  const csrf = await csrfOf(page)
  const answers = await Promise.all(
    LEG_STRIKES.map(async (patch) => {
      const answer = await page.request.post('/api/v1/strategies/validate', {
        headers: { 'X-SSP-CSRF': csrf },
        data: { spec: toDocument(withLeg(patch)) },
      })
      return { rule: patch.strike, status: answer.status(), body: await answer.json() }
    }),
  )
  const refused = answers.filter(({ status }) => status !== 200)
  const unexplained = refused.flatMap(({ rule, body }) =>
    (body.error.details ?? [])
      .filter((detail: { message?: string }) => !WAITING_FOR_A_LATER_MILESTONE.test(detail.message ?? ''))
      .map((detail: { path?: string; message?: string; problem?: string }) => `${rule}: ${detail.path} ${detail.message ?? detail.problem}`),
  )
  expect(unexplained).toEqual([])
  expect(answers.find(({ rule }) => rule === 'ATM')?.status).toBe(200)
})

const HYBRID = { hybridActivation: '30', hybridBase: '150', hybridHard: '100' }

test('the server reads a ruin level and a hybrid stop of each mode as the builder writes them', async ({ page }) => {
  await signedInAsAdmin(page)
  const csrf = await csrfOf(page)
  const drafts: Partial<Draft>[] = [
    { ruinLevel: '25' },
    { ...HYBRID, hybridMode: 'protect_profit' },
    { ...HYBRID, hybridMode: 'cut_loss', hybridScaling: '100' },
    { ...HYBRID, hybridMode: 'protect_profit', hybridTrail: true, hybridTrailDistance: '25' },
  ]
  for (const draft of drafts) {
    const answer = await page.request.post('/api/v1/strategies/validate', {
      headers: { 'X-SSP-CSRF': csrf },
      data: { spec: toDocument({ ...straddle(), ...draft }) },
    })
    expect([draft, answer.status(), await answer.text()]).toEqual([draft, 200, expect.anything()])
  }
})
