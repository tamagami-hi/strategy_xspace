import { type Page, expect, test } from '@playwright/test'
import { type Draft, type LegDraft, leg, parameter, straddle, toDocument } from '../../src/builder/draft'
import { DRAFTS, LEG_RISK, STRIKES } from '../builder/drafts'
import { csrfOf, signedInAsAdmin, patiently } from './support'

const HYBRID = { hybridActivation: '30', hybridBase: '150', hybridHard: '100' }

const FOUND_ONLY_HERE: Partial<Draft>[] = [
  { ruinLevel: '25' },
  { ...HYBRID, hybridMode: 'protect_profit' },
  { ...HYBRID, hybridMode: 'cut_loss', hybridScaling: '100' },
  { ...HYBRID, hybridMode: 'protect_profit', hybridTrail: true, hybridTrailDistance: '25' },
]

const BELOW_THE_RATE_LIMIT_MS = 80
const NOT_IN_THIS_ARCHIVE = '/underlying/symbol E_UNDERLYING the archive holds no stock named M&M'

const PARAMETERS: Draft['parameters'] = [
  { ...parameter(), name: 'n', value: '1' },
  { ...parameter(), name: 'sl', value: '25' },
  { ...parameter(), name: 'tries', value: '1' },
  { ...parameter(), name: 'out', value: '15:15:00' },
  { ...parameter(), name: 'late', value: '09:30:00' },
]

function complete(draft: Draft): Draft {
  const waits = draft.legs.some((each) => each.momentum !== 'none')
  const onStock = draft.underlyingKind === 'stock' || draft.legs.some((each) => each.instrument === 'equity')
  const later = draft.sessionStart !== straddle().sessionStart
  return {
    ...draft,
    parameters: PARAMETERS,
    ...(waits ? { entry: 'between' } : {}),
    ...(onStock
      ? { underlying: 'M&M', underlyingKind: 'stock', legs: draft.legs.map((each) => ({ ...each, instrument: 'equity' })) }
      : {}),
    ...(later ? { at: '09:40:00', exitTime: '14:50:00' } : {}),
  }
}

function withLeg(patch: Partial<LegDraft>): Draft {
  return complete({ ...straddle(), legs: [{ ...leg('only', 'CE'), ...patch }] })
}

async function refusals(page: Page, csrf: string, drafts: Draft[]) {
  const found: string[] = []
  for (const [at, draft] of drafts.entries()) {
    await page.waitForTimeout(BELOW_THE_RATE_LIMIT_MS)
    const answer = await patiently(() => page.request.post('/api/v1/strategies/validate', {
      headers: { 'X-SSP-CSRF': csrf },
      data: { spec: toDocument(draft) },
    }))
    if (answer.status() !== 200) {
      const { error } = await answer.json()
      const details: { path?: string; message?: string; problem?: string }[] = error.details ?? [error]
      found.push(...details.map((detail) => `draft ${at}: ${detail.path ?? ''} ${detail.problem ?? ''} ${detail.message ?? ''}`))
    }
  }
  return found
}

test('the server reads every strike rule and every risk the builder writes', async ({ page }) => {
  await signedInAsAdmin(page)
  const drafts = [...STRIKES, ...LEG_RISK].map(withLeg)
  const refused = await refusals(page, await csrfOf(page), drafts)
  expect(refused.filter((each) => !each.includes(NOT_IN_THIS_ARCHIVE))).toEqual([])
  expect(refused).toHaveLength(drafts.filter((draft) => draft.underlyingKind === 'stock').length)
})

test('the server reads every section the builder writes', async ({ page }) => {
  await signedInAsAdmin(page)
  const drafts = [...DRAFTS, ...FOUND_ONLY_HERE].map((patch) => complete({ ...straddle(), ...patch }))
  const refused = await refusals(page, await csrfOf(page), drafts)
  expect(refused.filter((each) => !each.includes(NOT_IN_THIS_ARCHIVE))).toEqual([])
  expect(refused).toHaveLength(drafts.filter((draft) => draft.underlyingKind === 'stock').length)
})
