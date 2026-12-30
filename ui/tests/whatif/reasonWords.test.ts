import { describe, expect, it } from 'vitest'
import type { WhatIfReason, WhatIfRefusedReason } from '../../src/api/types/whatif'
import { reasonWords } from '../../src/whatif/reasonWords'
import { refusedWords } from '../../src/whatif/words'

const REFUSED: readonly WhatIfRefusedReason[] = ['few_past_days', 'no_past_run', 'no_vix', 'no_chain', 'no_minute', 'another_day', 'not_drawn', 'minutes_missing']
const NOT_KNOWN: readonly WhatIfReason[] = [...REFUSED, 'halted', 'a_path_without_a_price', 'not_measured_so_far_ahead', 'not_opened_yet', 'past_the_expiry', 'under_30_minutes_left', 'a_traded_price', 'no_range', 'not_traded', 'one_with_time', 'at_every_level', 'less_than_it_pays_at_once', 'no_volatility_fits', 'level_not_judged_yet', 'level_not_good_enough', 'out_of_reach']

describe('the words of a reason', () => {
  it.each(NOT_KNOWN)('are plain ones and not its name: %s', (reason) => {
    const words = reasonWords(reason)
    expect(words).not.toBe(reason.replaceAll('_', ' '))
    expect(words).toMatch(/^[a-zI].* .*[a-z]$/)
  })

  it.each(REFUSED)('are the same where a start is refused for it: %s', (reason) => {
    expect(refusedWords(reason)).toBe(reasonWords(reason))
  })

  it('are different for every reason', () => {
    expect(new Set(NOT_KNOWN.map(reasonWords)).size).toBe(NOT_KNOWN.length)
  })
})
