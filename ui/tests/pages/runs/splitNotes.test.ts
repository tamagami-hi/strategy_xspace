import { describe, expect, it } from 'vitest'
import type { StockSplit } from '../../../src/api/types'
import type { SetupSpec } from '../../../src/api/types/runs'
import { splitNotes } from '../../../src/pages/runs/splitNotes'
import { CATALOGUE } from '../../builder/catalogue'
import { BONUS, withSplits } from './splitFixtures'

const RANGE = { from: '2026-10-19', to: '2026-10-30' }
const LEFT =
  'The days before 2026-10-28 are left out: before the 1:1 bonus of RELIANCE on 2026-10-28, its shares, futures and options are on two price scales.'

function version(leg: 'future' | 'equity', type: 'intraday' | 'btst' = 'intraday', reads_derivatives = false) {
  const spec = {
    underlying: { type: 'stock', symbol: 'RELIANCE' },
    strategy_type: { type },
    legs: [{ instrument: { type: leg } }],
  } as unknown as SetupSpec
  return { spec, reads_derivatives }
}

describe('what a range that meets a split leaves out', () => {
  it('names the days before it for a strategy that trades or reads futures or options', () => {
    const catalogue = withSplits([BONUS])
    expect(splitNotes(catalogue, version('future'), RANGE)).toEqual([LEFT])
    expect(splitNotes(catalogue, version('equity', 'intraday', true), RANGE)).toEqual([LEFT])
    const [none] = splitNotes(catalogue, version('future'), { ...RANGE, to: '2026-10-27' })
    expect(none).toMatch(/^No day of this range is run: before the 1:1 bonus/)
    expect(splitNotes(catalogue, version('future'), { from: '2026-10-28', to: '2026-10-30' })).toEqual([])
  })

  it('names the last of two splits, since every day before it goes', () => {
    const later: StockSplit = { ...BONUS, id: 2, kind: 'split', new_shares: 5, first_day: '2026-10-30' }
    const [note, ...more] = splitNotes(withSplits([BONUS, later]), version('future'), RANGE)
    expect(note).toMatch(/^The days before 2026-10-30 are left out: before the 5-for-1 split/)
    expect(more).toEqual([])
  })

  it('names only a position held over it for the shares alone, and nothing within the day', () => {
    const catalogue = withSplits([BONUS])
    expect(splitNotes(catalogue, version('equity'), RANGE)).toEqual([])
    const held = 'A position held over the 1:1 bonus of RELIANCE on 2026-10-28 is left out of every figure.'
    expect(splitNotes(catalogue, version('equity', 'btst'), RANGE)).toEqual([held])
    expect(splitNotes(catalogue, version('equity', 'btst'), { ...RANGE, to: '2026-10-27' })).toEqual([])
  })

  it('says a proposed one leaves nothing out yet, and nothing without a row', () => {
    const proposed = withSplits([{ ...BONUS, kind: null, confirmed: false }])
    const waiting = 'A split or bonus of RELIANCE on 2026-10-28 is proposed and not confirmed, so nothing is left out for it yet.'
    expect(splitNotes(proposed, version('future'), RANGE)).toEqual([waiting])
    expect(splitNotes(CATALOGUE, version('future'), RANGE)).toEqual([])
    expect(splitNotes(undefined, version('future'), RANGE)).toEqual([])
  })
})
