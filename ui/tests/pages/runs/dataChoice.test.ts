import { describe, expect, it } from 'vitest'
import type { Catalogue } from '../../../src/api/types'
import type { SetupSpec } from '../../../src/api/types/runs'
import {
  CANDLE_DELTAS,
  type CandleForm,
  EMPTY_CANDLES,
  candleProblems,
  candlesOf,
  chosenData,
  coarseRefused,
  dataOffer,
  deltaShown,
  entryIvShown,
  fillsOther,
  minutesWhyNot,
  timeframesFor,
} from '../../../src/pages/runs/dataChoice'
import { namedPart, runParts } from '../../../src/pages/runs/runBodies'
import { EMPTY_FORM, backing } from '../../../src/pages/runs/setup'
import { CATALOGUE } from '../../builder/catalogue'
import { FUTURE_LEG, OPTION_LEG } from './setupFixtures'

function spec(legs: object[] = [OPTION_LEG]): SetupSpec {
  return {
    underlying: { type: 'index', name: 'NIFTY' },
    strategy_type: { type: 'intraday' },
    legs,
    parameters: {},
    filters: { dte: null, weekdays: null, vix: null },
    slippage: { pct_of_premium: null },
  } as SetupSpec
}

function withMinutes(read: string[] | undefined, sources = ['seconds', 'minutes']): Catalogue {
  return {
    ...CATALOGUE,
    underlyings: CATALOGUE.underlyings.map((entry) =>
      entry.name === 'NIFTY' ? { ...entry, sources, minute_instruments: read } : entry,
    ),
  } as Catalogue
}

const CHOSEN: CandleForm = {
  data: 'minutes',
  barTimeframe: '5m',
  candlePath: 'adverse',
  candleSlippage: '25',
  candleIv: 'fyers',
  candleDelta: 'black76',
  candleEntryIv: 'own',
  otherDays: false,
}
const RANGE = { from: '2026-10-19', to: '2026-10-28' }

describe('the data a run may read', () => {
  it('offers minutes only where the range holds them and an ohlc run reads every instrument traded', () => {
    expect(minutesWhyNot(withMinutes(['options']), spec())).toBeNull()
    expect(minutesWhyNot(withMinutes(undefined, ['seconds']), spec())).toBe('no minute candles of NIFTY in this range')
    expect(minutesWhyNot(withMinutes([]), spec())).toBe("an ohlc run reads none of NIFTY's minute candles yet")
    expect(minutesWhyNot(withMinutes(['options']), spec([OPTION_LEG, FUTURE_LEG]))).toBe(
      "an ohlc run reads only the options of NIFTY's minute candles, not its futures",
    )
    expect(minutesWhyNot(undefined, spec())).toBe('the catalogue is being read')
  })

  it('takes the asked choice where it is offered, the first offered otherwise, and none when nothing is', () => {
    const both = { seconds: null, minutes: null }
    const minutesOnly = { seconds: 'the archive cannot back this range', minutes: null }
    expect(chosenData('both', both, true)).toBe('both')
    expect(chosenData('both', both, false)).toBe('seconds')
    expect(chosenData('seconds', minutesOnly, true)).toBe('minutes')
    expect(chosenData('minutes', { seconds: null, minutes: 'no minute candles of NIFTY in this range' }, true)).toBe('seconds')
    expect(chosenData('seconds', { seconds: 'x', minutes: 'y' }, true)).toBeNull()
  })

  it('offers seconds as the archive backs the range', () => {
    const catalogue = withMinutes(['options'])
    expect(dataOffer(catalogue, spec(), backing(catalogue, spec()))).toEqual({ seconds: null, minutes: null })
  })
})

describe('the candle fields', () => {
  it('chooses none of them for the user', () => {
    expect(candleProblems({ ...EMPTY_CANDLES, data: 'minutes' }, null)).toEqual([
      'Choose the bar timeframe',
      'Choose the candle path',
      'The candle slippage is a whole number of paise, 0 or more',
      'Choose the IV form',
    ])
    expect(candlesOf({ ...EMPTY_CANDLES, data: 'minutes' })).toBeNull()
    expect(candleProblems(CHOSEN, null)).toEqual([])
    expect(candlesOf(CHOSEN)).toEqual({ path: 'adverse', slippage_paise: 25, iv: 'fyers', delta: 'black76', entry_iv: 'own' })
  })

  it('takes a slippage of whole paise from 0 alone', () => {
    for (const text of ['', '-1', '0.5', 'ten', '4294967296']) {
      expect(candlesOf({ ...CHOSEN, candleSlippage: text })).toBeNull()
    }
    expect(candlesOf({ ...CHOSEN, candleSlippage: ' 0 ' })?.slippage_paise).toBe(0)
  })

  it("decides on our own delta unless FYERS' own is chosen, and shows FYERS' for a run stored without one", () => {
    expect(EMPTY_CANDLES.candleDelta).toBe('black76')
    expect(CANDLE_DELTAS.map(([value]) => value)).toEqual(['black76', 'fyers'])
    expect(candlesOf({ ...CHOSEN, candleDelta: 'fyers' })?.delta).toBe('fyers')
    expect(deltaShown({ delta: 'black76' })).toBe('Delta: Ours (Black-76 on each close)')
    expect(deltaShown({ delta: 'fyers' })).toBe("Delta: FYERS' own (2 decimals; ours in the gaps)")
    expect(deltaShown({})).toBe("Delta: FYERS' own (2 decimals; ours in the gaps)")
  })

  it("keeps our own IV at each entry unless FYERS' is chosen, and says what a run stored without the choice kept", () => {
    expect(EMPTY_CANDLES.candleEntryIv).toBe('own')
    expect(candlesOf({ ...CHOSEN, candleEntryIv: 'fyers' })).toEqual({ ...candlesOf(CHOSEN), entry_iv: 'fyers' })
    expect(entryIvShown({ iv: 'fyers', entry_iv: 'own' })).toBe('IV kept at each entry: Ours, at the moment of the entry')
    expect(entryIvShown({ iv: null, entry_iv: 'fyers' })).toBe("IV kept at each entry: FYERS' own, of the last closed minute")
    expect(entryIvShown({ iv: 'black76' })).toBe('IV kept at each entry: as its IV form reads it')
    expect(entryIvShown({ iv: null })).toBe('IV kept at each entry: none, since the run chose no IV form')
  })

  it('offers 1m alone to a strategy that counts minutes, and refuses a coarser one already chosen', () => {
    expect(timeframesFor(null)).toEqual(['1m', '3m', '5m', '10m', '15m', '30m', '60m'])
    expect(timeframesFor('a VWAP is worked from one-minute candles')).toEqual(['1m'])
    expect(coarseRefused(null)).toBeNull()
    expect(coarseRefused('a VWAP is worked from one-minute candles')).toBe(
      '3m to 60m are not offered: a VWAP is worked from one-minute candles, which a 3m to 60m ohlc run does not walk',
    )
    expect(candleProblems(CHOSEN, 'spike() counts one-minute candles')).toEqual(['Choose the bar timeframe'])
  })
})

describe('the runs sent', () => {
  const settings = { range: RANGE, capital: null, oneMinuteOnly: null, hybrid: false }

  it('sends one per-second run for seconds and one ohlc run on the chosen candles for minutes', () => {
    expect(runParts('seconds', { ...EMPTY_FORM, ...CHOSEN }, settings)).toEqual([
      { suffix: null, fields: expect.objectContaining({ data_mode: 'per_second', bar_timeframe: null }) },
    ])
    expect(runParts('minutes', { ...EMPTY_FORM, ...CHOSEN }, settings)).toEqual([
      {
        suffix: null,
        fields: expect.objectContaining({
          data_mode: 'ohlc',
          bar_timeframe: '5m',
          fill_model: 'next_bar_open',
          fill_delay_seconds: null,
          candles: { path: 'adverse', slippage_paise: 25, iv: 'fyers', delta: 'black76', entry_iv: 'own' },
        }),
      },
    ])
  })

  it('sends a minutes run without the untrusted days, a choice of the seconds', () => {
    const asked = { ...EMPTY_FORM, ...CHOSEN, includeUntrusted: true }
    expect(runParts('minutes', asked, settings)[0]?.fields.include_untrusted_days).toBe(false)
    expect(runParts('seconds', asked, settings)[0]?.fields.include_untrusted_days).toBe(true)
  })

  it('sends the chosen type first, with the other filling the days it lacks, when asked where both hold the range (Q199)', () => {
    const both = { ...settings, hybrid: true }
    expect(runParts('seconds', EMPTY_FORM, both)).toEqual([])
    expect(runParts('seconds', { ...EMPTY_FORM, ...CHOSEN }, both)).toEqual([
      {
        suffix: null,
        fields: expect.objectContaining({
          data_mode: 'hybrid',
          bar_timeframe: '5m',
          fill_model: 'next_touch',
          fill_delay_seconds: 1,
          candles: { path: 'adverse', slippage_paise: 25, iv: 'fyers', delta: 'black76', entry_iv: 'own', prefer: 'seconds' },
        }),
      },
    ])
    expect(runParts('seconds', { ...EMPTY_FORM, ...CHOSEN, candleIv: '' }, both)).toEqual([])
    expect(runParts('minutes', { ...EMPTY_FORM, ...CHOSEN }, both)).toEqual([
      {
        suffix: null,
        fields: expect.objectContaining({
          data_mode: 'hybrid',
          bar_timeframe: '5m',
          fill_model: 'next_touch',
          fill_delay_seconds: 1,
          candles: { path: 'adverse', slippage_paise: 25, iv: 'fyers', delta: 'black76', entry_iv: 'own', prefer: 'minutes' },
        }),
      },
    ])
    const pair = runParts('both', { ...EMPTY_FORM, ...CHOSEN }, both)
    expect(pair.map((part) => part.fields.data_mode)).toEqual(['per_second', 'ohlc'])
  })

  it('lets the other type fill in for an index or a stock whose range both hold, on a run or a sweep alike', () => {
    const both = { seconds: null, minutes: null }
    expect(fillsOther(both, spec())).toBe(true)
    expect(fillsOther({ seconds: 'the archive cannot back this range', minutes: null }, spec())).toBe(false)
    const stock = { ...spec(), underlying: { type: 'stock', symbol: 'RELIANCE' } } as SetupSpec
    expect(fillsOther(both, stock)).toBe(true)
    expect(fillsOther({ seconds: null, minutes: 'no minute candles of RELIANCE in this range' }, stock)).toBe(false)
    expect(fillsOther(both, undefined)).toBe(false)
  })

  it('sends both over one range, each named by its data, and nothing while a candle field is unchosen', () => {
    const parts = runParts('both', { ...EMPTY_FORM, ...CHOSEN }, settings)
    expect(parts.map((part) => [part.suffix, part.fields.data_mode, part.fields.date_from, part.fields.date_to])).toEqual([
      ['per second', 'per_second', '2026-10-19', '2026-10-28'],
      ['5m candles', 'ohlc', '2026-10-19', '2026-10-28'],
    ])
    expect(parts[0]?.fields.candles).toBeUndefined()
    expect(runParts('both', { ...EMPTY_FORM, ...CHOSEN, candleIv: '' }, settings)).toEqual([])
    expect(runParts(null, EMPTY_FORM, settings)).toEqual([])
    expect(namedPart('Straddle', '5m candles')).toBe('Straddle, 5m candles')
    expect(namedPart('Straddle', null)).toBe('Straddle')
  })
})
