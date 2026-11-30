import { describe, expect, it } from 'vitest'
import type { LevelDef } from '../../../src/api/types/replay'
import { keysOn, lineChoicesOf, rungsLabel, shortened } from '../../../src/replay/charts/strategyLines'

const LADDER_TEXT =
  '1.02 * first_known(ema(straddle("atm"), 5340), ema(straddle("atm"), 3300), ema(straddle("atm"), 2040), ema(straddle("atm"), 1260), ema(straddle("atm"), 780), ema(straddle("atm"), 480))'
const RUNG_LENGTHS = ['89 min', '55 min', '34 min', '21 min', '13 min', '8 min']

function def(key: string, role: string, label: string): LevelDef {
  return { key, role, unit: 'paise', chart: { type: 'atm_straddle' }, label, condition: 'exit:0', part: 0, clock: 'second' }
}

const ENTRY = { ...def('entry:0:0:right', 'entry_line', 'ago(spot, 15m)'), chart: { type: 'spot' as const }, condition: 'entry:0' }
const TRAILING = def('exit:0:0:right', 'trailing_line', LADDER_TEXT)
const RUNGS = RUNG_LENGTHS.map((length, at) => ({ ...def(`exit:0:0:right:rung:${at}`, 'rung', length), clock: 'changes' as const }))
const LEVEL = { ...def('exit:0:1:right', 'level', '5000'), part: 1, clock: 'constant' as const }

describe("a chart's strategy lines as indicators", () => {
  it('give each line a checkbox titled by its role and text, shortened, with the full text kept for its title', () => {
    const choices = lineChoicesOf('the spike', [ENTRY])
    expect(choices).toEqual([
      { id: expect.any(String), label: 'entry line ago(spot, 15m)', title: 'entry line ago(spot, 15m)', keys: ['entry:0:0:right'], slot: 0 },
    ])
  })

  it("give a first_known ladder's rungs one checkbox after the line that reads them, worded from the lengths there", () => {
    const choices = lineChoicesOf('the spike', [TRAILING, ...RUNGS, LEVEL])
    expect(choices.map(({ label }) => label)).toEqual(['trailing line 1.02 * first_known(…)', 'Fibonacci rungs (8 to 89 min)', 'level 5000'])
    expect(choices[0].title).toBe(`trailing line ${LADDER_TEXT}`)
    expect(choices[1].keys).toEqual(RUNGS.map(({ key }) => key))
    expect(choices[1].title).toBe(`The rungs of trailing line ${LADDER_TEXT}: ${RUNG_LENGTHS.join(', ')}`)
    expect(choices.map(({ slot }) => slot)).toEqual([0, null, 7])
  })

  it("key each choice by the strategy, the line and its text, so another strategy's lines start off", () => {
    const mine = lineChoicesOf('the spike', [ENTRY, TRAILING, ...RUNGS])
    const theirs = lineChoicesOf('the straddle', [ENTRY, TRAILING, ...RUNGS])
    const changed = lineChoicesOf('the spike', [{ ...ENTRY, label: 'ago(spot, 30m)' }])
    expect(new Set([...mine, ...theirs].map(({ id }) => id)).size).toBe(6)
    expect(changed[0].id).not.toBe(mine[0].id)
    expect(lineChoicesOf('the spike', [ENTRY, TRAILING, ...RUNGS]).map(({ id }) => id)).toEqual(mine.map(({ id }) => id))
  })

  it('draw the keys of the choices turned on, and nothing of a choice left off', () => {
    const choices = lineChoicesOf('the spike', [TRAILING, ...RUNGS, LEVEL])
    expect(keysOn(choices, [])).toEqual(new Set())
    expect(keysOn(choices, [choices[1].id, 'a line of another chart'])).toEqual(new Set(RUNGS.map(({ key }) => key)))
    expect(keysOn(choices, [choices[0].id, choices[2].id])).toEqual(new Set(['exit:0:0:right', 'exit:0:1:right']))
  })
})

describe('the words of a choice', () => {
  it('keep a short title whole and fold the longest brackets first until it fits', () => {
    expect(shortened('entry line 0.98 * highest(atm_iv, 10m)')).toBe('entry line 0.98 * highest(atm_iv, 10m)')
    expect(shortened('trailing line 1.02 * ema(straddle("atm"), 3)')).toBe('trailing line 1.02 * ema(…)')
    expect(shortened('line ema(spot, 9) - sma(spot, 21) + highest(straddle("atm"), 30m)')).toBe('line ema(spot, 9) - sma(…) + highest(…)')
    expect(shortened('line spot + vix + atm_iv + spot_change + vix_change + iv_change')).toBe('line spot + vix + atm_iv + spot_change…')
  })

  it('name rungs Fibonacci only when every length is one, and give the span in the lengths present', () => {
    expect(rungsLabel(RUNG_LENGTHS)).toBe('Fibonacci rungs (8 to 89 min)')
    expect(rungsLabel(['5 min', '10 min', '20 min'])).toBe('Rungs (5 to 20 min)')
    expect(rungsLabel(['13 min', '8 min'])).toBe('Rungs (8 to 13 min)')
    expect(rungsLabel(['2 min', '30 s'])).toBe('Rungs (30 s to 2 min)')
    expect(rungsLabel(['high(spot)', 'low(spot)'])).toBe('Rungs (high(spot), low(spot))')
  })
})
