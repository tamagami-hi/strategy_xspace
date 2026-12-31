import { render, screen, within } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import type { PeakSince, WhatIfReason, WhatIfSetting } from '../../src/api/types/whatif'
import { PeakPart } from '../../src/whatif/PeakPart'
import { SETTING } from './answers'

const HALF_PAST_TEN = Date.UTC(2021, 1, 1, 5, 0)
const AT_THE_MONEY_THEN = 'pe:2470000'
const HIGHER = 'pe:2480000'
const FELL: PeakSince = {
  since_ts: HALF_PAST_TEN - 40 * 60_000,
  way: 'fall',
  highest: { paise: 9300, ts: HALF_PAST_TEN, spot_paise: 2_470_000 },
  days_highest: { paise: 11_050, ts: HALF_PAST_TEN - 70 * 60_000 },
  level_to_see_it_again_paise: 2_465_400,
  moves_still_paise: -19_600,
  measured_as_far_percent: 3,
  went: { index_paise: -5300, time_paise: -1700, cooled_paise: -800 },
  worth_at_the_peak_s_level: [
    { by_ts: HALF_PAST_TEN + 150 * 60_000, paise: 7150, taken_paise: 2150, by_time_paise: 1500, by_calmer_prices_paise: 650 },
    { by_ts: HALF_PAST_TEN + 300 * 60_000, paise: 6200, taken_paise: 3100, by_time_paise: 3850, by_calmer_prices_paise: -750 },
  ],
  missing: {},
}
const ROSE: PeakSince = { ...FELL, way: 'rise', level_to_see_it_again_paise: 2_504_600, moves_still_paise: 19_600 }
const RUPEES = /₹([\d,.]*\d)/

function shown(peak: PeakSince | null, contract = HIGHER, reason: WhatIfReason = 'no_fast_move') {
  const setting: WhatIfSetting = { ...SETTING, strikes: { ...SETTING.strikes, at_the_money_paise: 2_485_000 } }
  return render(<PeakPart peak={peak} contract={contract} setting={setting} reason={reason} />)
}

function part() {
  return screen.getByRole('region', { name: 'The peak' })
}

function parts() {
  return within(screen.getByRole('list', { name: 'Where it went' })).getAllByRole('listitem')
}

function backAtTheLevel() {
  return within(screen.getByRole('list', { name: 'If the index is back there' })).getAllByRole('listitem').map((each) => each.textContent)
}

function paise(text: string | null) {
  return Math.round(Number((RUPEES.exec(text ?? '')?.[1] ?? '').replaceAll(',', '')) * 100)
}

function withheld(reason: WhatIfReason): PeakSince {
  return { ...FELL, level_to_see_it_again_paise: null, moves_still_paise: null, went: null, missing: { level_to_see_it_again: reason, moves_still: reason, went: reason } }
}

describe('the peak after a fast move', () => {
  it('is no part of the page without a fast move', () => {
    const { container } = shown(null)
    expect(container).toBeEmptyDOMElement()
  })

  it.each([
    ['no_index', 'the index has no price at this minute'],
    ['not_traded_since_the_move_began', 'it has not traded since the fast move began'],
  ] as const)('says why it is not known when there is another reason (%s)', (reason, words) => {
    shown(null, HIGHER, reason)
    expect(part()).toHaveTextContent(`The peak is not known: ${words}.`)
  })

  it('says of an index unknown at the peak that it is, and gives no strike as at the money', () => {
    const { highest } = FELL
    shown({ ...FELL, highest: { ...highest, spot_paise: null }, missing: { 'highest.spot': 'no_index' } }, AT_THE_MONEY_THEN)
    expect(part()).toHaveTextContent('₹93.00 at 10:30, the index then unknown. To be worth that again now, the index must be at 24,654.')
    expect(part()).not.toHaveTextContent('only if the index does')
  })

  it("names the level's own reason, not another field's", () => {
    shown({
      ...FELL,
      level_to_see_it_again_paise: null,
      moves_still_paise: null,
      missing: { 'highest.spot': 'no_index', level_to_see_it_again: 'no_price', moves_still: 'no_price' },
    })
    expect(part()).toHaveTextContent('The level it takes now is not known: the rule finds no price for it.')
  })

  it('says why the parts cannot be told while the level still stands', () => {
    shown({ ...FELL, went: null, missing: { went: 'part_of_the_settlement_is_known' } })
    expect(part()).toHaveTextContent('the index must be at 24,654')
    expect(part()).toHaveTextContent('What has gone since the peak is unknown. It is undone if the index falls 196 points again')
    expect(part()).toHaveTextContent('Where it went is not known: in the last half hour part of the settlement is known.')
    expect(screen.queryByRole('list', { name: 'Where it went' })).not.toBeInTheDocument()
  })

  it("names the price, its minute, the index then and the level it takes now, with the day's highest in small type", () => {
    shown(FELL)
    expect(
      screen.getByText('Its highest price since the fall began: ₹93.00 at 10:30, with the index at 24,700. To be worth that again now, the index must be at 24,654.'),
    ).toBeVisible()
    expect(screen.getByText("The day's highest price: ₹110.50 at 09:20.")).toBeVisible()
  })

  it("says so where the peak is the day's highest price", () => {
    shown({ ...FELL, days_highest: { paise: 9300, ts: HALF_PAST_TEN } })
    expect(screen.getByText("It is the day's highest price too.")).toBeVisible()
  })

  it('puts the sentences to the buyer and to the seller together, the spread under both', () => {
    shown(FELL)
    const [buyer, seller, spread] = [
      /^For ₹93\.00 the index must fall another 196 points from here\.$/,
      /^₹78\.00 has gone since the peak\. It is undone if the index falls 196 points again, and after a fast move that can happen within minutes\.$/,
      'Before the spread: a buyer gets the bid, a seller pays the ask, and after a shock they stand further apart.',
    ].map((words) => screen.getByText(words))
    expect(buyer.closest('dl')).not.toBeNull()
    expect(seller.closest('dl')).toBe(buyer.closest('dl'))
    expect(buyer.closest('dl')?.nextElementSibling).toBe(spread)
  })

  it('turns every word round after a rise', () => {
    shown(ROSE, 'ce:2480000')
    expect(part()).toHaveTextContent('Its highest price since the rise began')
    expect(part()).toHaveTextContent('the index must rise another 196 points from here')
    expect(part()).toHaveTextContent('It is undone if the index rises 196 points again')
    expect(part()).not.toHaveTextContent(/fall/)
  })

  it('splits what has gone into three parts that add up as they are shown', () => {
    shown(FELL)
    expect(parts().map((each) => each.textContent)).toEqual([
      '₹53.00 because the index came back',
      '₹17.00 because time passed',
      '₹8.00 because volatility cooled',
    ])
    const gone = paise(screen.getByText(/has gone since the peak/).textContent)
    expect(parts().reduce((sum, each) => sum + paise(each.textContent), 0)).toBe(gone)
  })

  it('names a part that gave something back as one, and still adds up', () => {
    shown({ ...FELL, went: { index_paise: -5300, time_paise: -1700, cooled_paise: 400 } })
    expect(parts()[2]).toHaveTextContent('₹4.00 the other way, because volatility rose')
    expect(part()).toHaveTextContent('₹66.00 has gone since the peak')
  })

  it('gives no cause to a part that did nothing', () => {
    shown({ ...FELL, went: { index_paise: -5300, time_paise: -1700, cooled_paise: 0 } })
    expect(parts()[2]).toHaveTextContent('₹0.00 from volatility')
    expect(parts()[2]).not.toHaveTextContent(/cooled|rose/)
  })

  it("says for each minute what the option is worth with the index back at the peak's level, and what time and calmer prices took by then", () => {
    shown(FELL)
    expect(backAtTheLevel()).toEqual([
      'If the index is back at 24,700 at 13:00, this option is worth ₹71.50. Time took ₹15.00 of its peak and calmer prices took ₹6.50.',
      'If the index is back at 24,700 at 15:30, this option is worth ₹62.00. Time took ₹38.50 of its peak; livelier prices gave back ₹7.50.',
    ])
    expect(part()).not.toHaveTextContent(/\bwill\b|likel|chance|probab|expect|should/i)
  })

  it('names the day where the minute is on another one', () => {
    shown({ ...FELL, worth_at_the_peak_s_level: [{ by_ts: HALF_PAST_TEN + 23 * 60 * 60_000, paise: 4000, taken_paise: 5300, by_time_paise: 5300, by_calmer_prices_paise: 0 }] })
    expect(backAtTheLevel()).toEqual(['If the index is back at 24,700 at 09:30 on 2 February, this option is worth ₹40.00. Time took ₹53.00 of its peak.'])
  })

  it('says of one figure that it is unknown, never 0', () => {
    shown({ ...FELL, worth_at_the_peak_s_level: [{ by_ts: HALF_PAST_TEN + 150 * 60_000, paise: null, taken_paise: null }] })
    expect(backAtTheLevel()).toEqual(['If the index is back at 24,700 at 13:00, the worth of this option is unknown.'])
  })

  it('tells what the option is worth where time alone is unknown, and the level as then where the index was', () => {
    shown({ ...FELL, highest: { ...FELL.highest, spot_paise: null }, worth_at_the_peak_s_level: [{ by_ts: HALF_PAST_TEN + 150 * 60_000, paise: 7150, taken_paise: null }] })
    expect(backAtTheLevel()).toEqual(['If the index is back where it stood then at 13:00, this option is worth ₹71.50. What has gone of its peak by then is unknown.'])
  })

  it('says the loss whole where the answer does not name its two parts', () => {
    const [{ by_ts, paise, taken_paise }] = FELL.worth_at_the_peak_s_level ?? []
    const whole = { by_ts, paise, taken_paise }
    const { unmount } = shown({ ...FELL, worth_at_the_peak_s_level: [{ ...whole, by_time_paise: null, by_calmer_prices_paise: null }], missing: { 'worth_at_the_peak_s_level.by_time_paise': 'no_smile' } })
    expect(backAtTheLevel()[0]).toMatch(/₹21\.50 of its peak is gone; how much of that time took is unknown: no option around the index traded at this minute\.$/)
    unmount()
    shown({ ...FELL, worth_at_the_peak_s_level: [whole] })
    expect(backAtTheLevel()[0]).toMatch(/₹21\.50 of its peak is gone; how much of that time took is unknown\.$/)
  })

  it.each([
    ['null with a reason', null, { worth_at_the_peak_s_level: 'no_price' }, 'the rule finds no price for it'],
    ['absent without one', undefined, {}, 'the answer gives no reason'],
    ['an empty list', [], { worth_at_the_peak_s_level: 'too_late' }, 'too little of the day is left'],
  ] as const)('says why there is no such sentence: %s', (_, worth, missing, words) => {
    shown({ ...FELL, worth_at_the_peak_s_level: worth, missing })
    expect(part()).toHaveTextContent(`What it is worth with the index back at the peak's level is not known: ${words}.`)
    expect(screen.queryByRole('list', { name: 'If the index is back there' })).not.toBeInTheDocument()
  })

  it.each([
    [AT_THE_MONEY_THEN, true],
    ['pe:2472500', true],
    ['straddle:2472500', true],
    [HIGHER, false],
    ['atm_straddle', false],
  ])('says of %s that it comes back only if the index does: %s', (contract, isSaid) => {
    shown(FELL, contract)
    expect(screen.queryAllByText('This comes back only if the index does.')).toHaveLength(isSaid ? 1 : 0)
  })

  it('says further than the rule was measured where there is no level', () => {
    shown({ ...FELL, level_to_see_it_again_paise: null, moves_still_paise: null, missing: { level_to_see_it_again: 'out_of_reach', moves_still: 'out_of_reach' } })
    expect(part()).toHaveTextContent('More than 3% away, further than the rule was measured.')
    expect(part()).toHaveTextContent('For ₹93.00 the index must fall more than 3% from here.')
    expect(part()).toHaveTextContent('It is undone if the index falls more than 3% again')
    expect(parts()).toHaveLength(3)
  })

  it('says that it stands at the peak now', () => {
    shown({ ...FELL, level_to_see_it_again_paise: 2_470_000, moves_still_paise: 0, went: { index_paise: 0, time_paise: 0, cooled_paise: 0 } })
    expect(part()).toHaveTextContent('It stands at that price now.')
    expect(part()).not.toHaveTextContent(/has gone|another|must be at/)
  })

  it.each(['atm_straddle', 'straddle:2470000'])('says of a straddle that none has been tested, whatever its side has passed (%s)', (contract) => {
    shown(withheld('peak_not_judged_yet'), contract)
    expect(part()).toHaveTextContent('What it takes to see the peak again is not shown: no straddle has been held against real premiums after a fast move.')
    expect(part()).not.toHaveTextContent(/fast falls|not shown yet|\d/)
  })

  it.each([
    ['peak_failed', 'What it takes to see the peak again is not shown: after fast falls the real premiums did not follow the rule.'],
    ['peak_not_judged_yet', 'What it takes to see the peak again is not shown yet: it has not been held against real premiums after fast falls.'],
  ] as const)('shows its reason and no number while its check has not passed (%s)', (reason, words) => {
    shown(withheld(reason))
    expect(part()).toHaveTextContent(words)
    expect(part().textContent?.replace(words, '')).not.toMatch(/\d/)
  })
})
