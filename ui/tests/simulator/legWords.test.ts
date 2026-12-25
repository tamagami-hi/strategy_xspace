import { describe, expect, it } from 'vitest'
import type { LegRuleState, LevelAsked } from '../../src/api/types/book'
import { eventName } from '../../src/format/events'
import { eventWords, stopWords, targetWords } from '../../src/simulator/legWords'

const HELD: LegRuleState = {
  leg: 1,
  stop_paise: null,
  stop_underlying_paise: null,
  stop_delta: null,
  target_paise: null,
  target_underlying_paise: null,
  target_delta: null,
  waiting: null,
  reentries: 0,
  reentries_left: null,
  events: [],
}
const ON_THE_UNDERLYING: LevelAsked = { type: 'underlying', value_paise: 1_000 }
const WHY = "on the underlying: its price at the leg's entry is not known, so it is never judged"

describe('a level on the underlying', () => {
  it('says it is never judged when the price at the entry is not known', () => {
    expect(stopWords(HELD, ON_THE_UNDERLYING)).toBe(`Stop ${WHY}`)
    expect(targetWords(HELD, ON_THE_UNDERLYING)).toBe(`Target ${WHY}`)
  })

  it('names its level when that price is known', () => {
    expect(stopWords({ ...HELD, stop_underlying_paise: 320_000 }, ON_THE_UNDERLYING)).toContain('Stop at underlying')
    expect(targetWords({ ...HELD, target_underlying_paise: 320_000 }, ON_THE_UNDERLYING)).toContain('Target at underlying')
  })

  it('says nothing of it on a leg with no such level or with none held', () => {
    expect(stopWords(HELD, null)).toBe('No stop')
    expect(targetWords(HELD)).toBe('No target')
    expect(stopWords({ ...HELD, leg: null }, ON_THE_UNDERLYING)).toBe('No stop')
  })
})

describe("a rule's event", () => {
  const ts = Date.parse('2026-10-29T10:00:05+05:30')

  it("says an exit waits for the leg's price in the words of a run's event", () => {
    const event = { ts, kind: 'exit_awaits_price', leg: 2, reason: 'trail', spot_paise: 2_506_000 } as const
    expect(eventWords(event)).toBe(`10:00:05 leg 2, trailed stop, underlying ₹25,060.00. ${eventName('exit_awaits_price')}`)
    expect(eventWords({ ...event, spot_paise: null })).toBe(`10:00:05 leg 2, trailed stop. ${eventName('exit_awaits_price')}`)
  })

  it('names an exit by its reason and price', () => {
    const event = { ts, kind: 'exit', leg: 1, reason: 'stop', price_paise: 10_400 } as const
    expect(eventWords(event)).toBe('10:00:05 leg 1 exited by its stop at ₹104.00')
  })
})
