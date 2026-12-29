import { describe, expect, it } from 'vitest'
import type { ChartSource } from '../../../src/replay/charts/source'
import { drawingOf, notesOf, pictureKey, switched, whyNotDrawn } from '../../../src/whatif/charts/picture'
import { FIRST_SWITCHES } from '../../../src/whatif/switches'
import { PICTURE } from '../answers'
import { MINUTE, SPOT_ANSWER, answer, closeOf, lineOf, spotWith } from '../madePicture'

const SPOT: ChartSource = { kind: 'spot' }
const PUT: ChartSource = { kind: 'pe', strike: 2_500_000 }
const IV: ChartSource = { kind: 'atm_iv' }

describe("a chart's part of a picture", () => {
  it('is asked for by the word of its content, and nothing is asked for content no path prices', () => {
    const words = ([
      SPOT,
      { kind: 'atm_straddle' },
      IV,
      PUT,
      { kind: 'ce', strike: 2_505_000 },
      { kind: 'straddle', strike: 2_500_000 },
      { kind: 'ce_iv', strike: 2_500_000 },
      { kind: 'pe_iv', strike: 2_500_000 },
      { kind: 'vix' },
      { kind: 'candle_future', expiry: '2026-08-25' },
      { kind: 'strategy_mtm' },
    ] satisfies ChartSource[]).map(pictureKey)
    expect(words).toEqual(['spot', 'atm_straddle', null, 'pe:2500000', 'ce:2505000', 'straddle:2500000', null, null, null, null, null])
  })

  it('is in rupees, a level for each minute from its own on, with the names of its lines from the lowest up', () => {
    const drawn = drawingOf(answer(), SPOT)
    expect(drawn?.minute).toBe(closeOf(3))
    expect(drawn?.minutes).toEqual([3, 4, 5].map(closeOf))
    expect(drawn?.edges).toEqual({ lower: [100, 98, 97], upper: [100, 102, 103] })
    expect(drawn?.middle).toEqual([100, 100.1, 100.2])
    expect(drawn?.lines).toEqual([
      { name: 'lower', words: 'Lower extreme', levels: [100, 98.1, 97.2] },
      { name: 'normal', words: 'Normal', levels: [100, 100, 100.3] },
      { name: 'upper', words: 'Upper extreme', levels: [100, 101.9, 103.1] },
    ])
    expect(drawn?.grid).toEqual({ from: 96, step: 2, counts: SPOT_ANSWER.grid.counts, paths: 8 })
  })

  it('keeps an unknown level unknown, never 0', () => {
    const drawn = drawingOf(spotWith({ middle: [10_000, null, 0] }), SPOT)
    expect(drawn?.middle).toEqual([100, null, 0])
  })

  it("holds the day's first edges and those of an hour before on the spot alone, since the answer has them once", () => {
    const spot = drawingOf(answer(), SPOT)
    expect(spot?.outline).toEqual({ minutes: [3, 4, 5].map(closeOf), lower: [97.5, 97, 96.5], upper: [102.5, 103, 103.5] })
    expect(spot?.trace).toEqual({ minutes: [2, 3].map(closeOf), lower: [98.5, 98.2], upper: [101.5, 101.8] })
    const put = drawingOf(answer(), PUT)
    expect(put?.lines.map((line) => line.name)).toEqual(['lower', 'normal', 'upper', 'added'])
    expect([put?.outline, put?.trace]).toEqual([null, null])
  })

  it('has no trace in the first hour', () => {
    const early = answer({ ago: { after_ms: 60 * MINUTE, from_ts: null, lower: [], upper: [] } })
    expect(drawingOf(early, SPOT)?.trace).toBeNull()
    expect(drawingOf(early, SPOT)?.outline).not.toBeNull()
  })

  it('leaves out what a switch has put away, and keeps the edges and the lines', () => {
    const drawn = drawingOf(answer(), SPOT)
    const off = { cloud: false, outline: false, trace: false, closest: false, pivots: false, realDay: false }
    expect(drawn && switched(drawn, off)).toEqual({ ...drawn, grid: null, outline: null, trace: null })
    expect(drawn && switched(drawn, FIRST_SWITCHES)).toEqual({ ...drawn, outline: null, trace: null })
  })

  it('has no first cloud before the first picture of the session is there', () => {
    expect(drawingOf(answer({ first: null }), SPOT)?.outline).toBeNull()
  })

  it('says on the name of a line that trading halts where its levels end before the day', () => {
    const lines = [lineOf('lower', 10_000, 9_810, null), ...SPOT_ANSWER.lines.slice(1)]
    const drawn = drawingOf(spotWith({ lines }), SPOT)
    expect(drawn?.lines.map((line) => line.words)).toEqual(['Lower extreme, trading halts', 'Normal', 'Upper extreme'])
  })
})

describe('an edge that is open for a part of the way', () => {
  it('leaves the rest drawn, and is named with its reason', () => {
    const { edges, middle } = SPOT_ANSWER
    const open = { ...edges, upper: edges.upper.map((each, at) => (at === edges.upper.length - 1 ? null : each)) }
    const one = spotWith({ edges: open, middle, missing: { 'edges.upper': 'a_path_without_a_price' } })
    expect(whyNotDrawn(one, SPOT)).toBeNull()
    expect(drawingOf(one, SPOT)?.edges.upper.at(-1)).toBeNull()
    expect(drawingOf(one, SPOT)?.edges.lower.at(-1)).not.toBeNull()
    expect(notesOf(one, SPOT)).toEqual(['The upper edge is not known all the way: one path at least has no price there.'])
  })

  it('is named together with others of the same reason', () => {
    const halted = spotWith({ missing: { 'edges.lower': 'halted', 'edges.middle': 'halted', 'edges.upper': 'halted' } })
    expect(notesOf(halted, SPOT)).toEqual(['The upper edge, the middle and the lower edge are not known all the way: trading is halted there.'])
  })
})

describe('why a chart has no paths', () => {
  it('is said in words where the answer names the reason, and nothing is drawn', () => {
    const unread = spotWith({ missing: { edges: 'no_smile' } })
    expect(drawingOf(unread, SPOT)).toBeNull()
    expect(whyNotDrawn(unread, SPOT)).toBe('No option around the index traded at this minute, so nothing is drawn.')
    expect(whyNotDrawn(spotWith({ missing: { middle: 'prices_not_passed' } }), SPOT)).toBe("No paths are drawn here: the rule's prices have not passed their test.")
  })

  it('is said where the engine has no value of a chart at all, and nothing of it is drawn', () => {
    const without = spotWith({ edges: { lower: [], upper: [] }, middle: [], lines: [null, null, null, null], grid: null as never, missing: { values: 'not_drawn' } })
    expect(drawingOf(without, SPOT)).toBeNull()
    expect(whyNotDrawn(without, SPOT)).toBe('No paths are drawn here: drawing it failed.')
    expect(notesOf(without, SPOT)).toEqual([])
  })

  it('is nothing for a chart that is drawn or was not asked for yet', () => {
    expect(whyNotDrawn(answer(), SPOT)).toBeNull()
    expect(whyNotDrawn(null, SPOT)).toBeNull()
  })
})

describe('what is to be known of a chart', () => {
  it.each<ChartSource>([{ kind: 'vix' }, { kind: 'atm_iv' }, { kind: 'pe_iv', strike: 2_500_000 }])('is of a volatility that it has no path, before anything is asked: %o', (source) => {
    const words = "No path is drawn for a volatility: the options' prices on the paths hold it already."
    expect([null, answer()].map((picture) => notesOf(picture, source))).toEqual([[words], [words]])
    expect([drawingOf(answer(), source), whyNotDrawn(answer(), source)]).toEqual([null, null])
  })

  it('is of a content the paths price in no picture that they do not', () => {
    const words = 'No path is drawn here: the paths price the index and its options, and nothing else.'
    const others: ChartSource[] = [{ kind: 'strategy_mtm' }, { kind: 'candle_future', expiry: '2021-02-25' }]
    expect(others.map((source) => notesOf(answer(), source))).toEqual([[words], [words]])
  })

  it('is also that a price lies beyond the traded strikes, and how many paths have none', () => {
    const picture = spotWith({ beyond_traded_strikes: true, without_a_price: 12 }, { paths: 2_000 })
    expect(notesOf(picture, SPOT)).toEqual(['Beyond the last strike that traded at the start.', '12 of 2,000 paths have no price here.'])
  })

  it('is nothing of a chart like any other, nor of one that this picture does not hold', () => {
    expect(notesOf(answer(), SPOT)).toEqual([])
    expect(notesOf(null, SPOT)).toEqual([])
    expect(notesOf(answer(), { kind: 'ce', strike: 1 })).toEqual([])
  })

  it('is only why there is no path where none is drawn, which the chart says itself', () => {
    const without = spotWith({ missing: { edges: 'no_smile' }, beyond_traded_strikes: true, without_a_price: 3 })
    expect([notesOf(without, SPOT), whyNotDrawn(without, SPOT)]).toEqual([[], 'No option around the index traded at this minute, so nothing is drawn.'])
  })
})

describe("the engine's own example", () => {
  it('is drawn whole: a level for each of its minutes, four lines, and no trace in the first hour', () => {
    const drawn = drawingOf(PICTURE, SPOT)
    expect(drawn?.minutes).toHaveLength(PICTURE.minutes)
    expect(drawn?.minutes.at(-1)).toBe(PICTURE.closes_ts)
    expect(drawn?.lines.map(({ name, levels }) => [name, levels.length])).toEqual(['lower', 'normal', 'upper', 'added'].map((name) => [name, PICTURE.minutes]))
    expect(drawn?.trace).toBeNull()
    expect(drawingOf(PICTURE, { kind: 'atm_straddle' })?.edges.lower[0]).toBe(133.75)
  })
})

describe('the chart of the at-the-money straddle', () => {
  it('says that its strike moves with each path, and the straddle at one strike does not', () => {
    const rolling = 'Each path changes to the strike at its own money, so this shows the decay, not what one straddle once bought or sold is worth. A dot under the real day marks a minute in which its own strike changed.'
    const picture = answer({ charts: ['atm_straddle', 'straddle:2500000'].map((of) => ({ ...answer().charts[0], of, missing: {} })) })
    expect([picture, answer(), null].map((each) => notesOf(each, { kind: 'atm_straddle' }))).toEqual([[rolling], [rolling], [rolling]])
    expect(notesOf(picture, { kind: 'straddle', strike: 2_500_000 })).toEqual([])
  })
})
