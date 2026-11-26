import { describe, expect, it } from 'vitest'
import type { PlanRow } from '../../../src/api/types'
import type { SetupSpec } from '../../../src/api/types/runs'
import {
  EMPTY_FORM,
  backing,
  benchmarkOf,
  capitalOf,
  daySources,
  delayOf,
  fieldsOf,
  modelChosen,
  needsDteAnswer,
  rangeProblem,
  touchAfter,
  tradedBy,
  wholeRange,
  withPlansKnown,
} from '../../../src/pages/runs/setup'
import { CATALOGUE } from '../../builder/catalogue'
import { EQUITY_LEG, FUTURE_LEG, OPTION_LEG, withInstrument } from './setupFixtures'

function spec(patch: object): SetupSpec {
  return {
    underlying: { type: 'index', name: 'NIFTY' },
    strategy_type: { type: 'intraday' },
    legs: [OPTION_LEG],
    parameters: {},
    filters: { dte: null, weekdays: null, vix: null },
    slippage: { pct_of_premium: null },
    ...patch,
  } as SetupSpec
}

const NO_FUTURES = { code: 'no_days', instrument: 'futures', message: 'the archive holds no futures day of NIFTY' }

describe('what a strategy trades', () => {
  it('names each instrument its legs trade once, in the catalogue order', () => {
    expect(tradedBy(spec({ legs: [FUTURE_LEG, OPTION_LEG, FUTURE_LEG] }))).toEqual(['options', 'futures'])
    expect(tradedBy(spec({ legs: [EQUITY_LEG] }))).toEqual(['equity'])
  })

  it('reads the archive folder of each instrument', () => {
    expect(daySources(spec({}))).toEqual(['index:NIFTY'])
    expect(daySources(spec({ legs: [OPTION_LEG, FUTURE_LEG] }))).toEqual(['index:NIFTY', 'index_fno'])
    expect(daySources(spec({ underlying: { type: 'stock', symbol: 'M&M' }, legs: [FUTURE_LEG, EQUITY_LEG] }))).toEqual(['stocks'])
  })
})

describe('what the catalogue backs', () => {
  it('backs a strategy when every instrument it trades is backtestable', () => {
    const found = backing(CATALOGUE, spec({}))
    expect(found.backtestable).toBe(true)
    expect(found.reasons).toEqual([])
    expect(found.instruments.map((each) => each.instrument)).toEqual(['options'])
  })

  it('takes the reasons of a leg instrument, though the others could run', () => {
    const catalogue = withInstrument('NIFTY', { instrument: 'futures', backtestable: false, reasons: [NO_FUTURES] })
    const found = backing(catalogue, spec({ legs: [OPTION_LEG, FUTURE_LEG] }))
    expect(found.backtestable).toBe(false)
    expect(found.reasons).toEqual([NO_FUTURES.message])
  })

  it('refuses an instrument the archive does not list for the underlying', () => {
    const found = backing(CATALOGUE, spec({ underlying: { type: 'stock', symbol: 'RELIANCE' }, legs: [EQUITY_LEG] }))
    expect(found.backtestable).toBe(false)
    expect(found.reasons).toEqual(['the archive lists no equity of RELIANCE'])
  })

  it('matches the kind as well as the name, as the server does', () => {
    const found = backing(CATALOGUE, spec({ underlying: { type: 'stock', symbol: 'NIFTY' } }))
    expect(found.reasons).toEqual(['the archive holds no stock named NIFTY'])
  })

  it('states a reason once, whether the underlying or its instrument gives it', () => {
    const found = backing(CATALOGUE, spec({ underlying: { type: 'index', name: 'NIFTYNXT50' } }))
    expect(found.reasons).toEqual(['NIFTYNXT50 is in the archive, but no exchange is classified for it'])
  })

  it('knows nothing before the catalogue answers', () => {
    expect(backing(undefined, spec({}))).toEqual({ instruments: [], reasons: [], backtestable: false })
  })
})

describe('the range offered', () => {
  it('is the days every traded instrument has', () => {
    const catalogue = withInstrument('NIFTY', { instrument: 'futures', first_date: '2026-10-21', last_date: '2026-11-02' })
    expect(wholeRange(backing(catalogue, spec({ legs: [OPTION_LEG, FUTURE_LEG] })))).toEqual({
      from: '2026-10-21',
      to: '2026-10-28',
    })
  })

  it('is none while an instrument has no day', () => {
    const catalogue = withInstrument('NIFTY', { instrument: 'futures', first_date: null, last_date: null })
    expect(wholeRange(backing(catalogue, spec({ legs: [OPTION_LEG, FUTURE_LEG] })))).toBeNull()
    expect(wholeRange(backing(undefined, spec({})))).toBeNull()
  })

  it('says what is wrong with a range the catalogue should not be asked about', () => {
    expect(rangeProblem(null)).toBe('Choose the first and the last day')
    expect(rangeProblem({ from: '2026-10-19', to: '' })).toBe('Choose the first and the last day')
    expect(rangeProblem({ from: '2026-10-20', to: '2026-10-19' })).toBe('The first day is after the last')
    expect(rangeProblem({ from: '2026-10-19', to: '2026-10-19' })).toBeNull()
  })
})

describe('the capital', () => {
  it('is empty for P&L-only metrics, or a positive number of rupees', () => {
    expect(capitalOf('')).toEqual({ paise: null, problem: null })
    expect(capitalOf('500000.50')).toEqual({ paise: 50000050, problem: null })
    expect(capitalOf('five').problem).toBe('Capital is a positive number of rupees')
    expect(capitalOf('0').problem).toBe('Capital is a positive number of rupees')
    expect(capitalOf('-5').problem).toBe('Capital is a positive number of rupees')
  })
})

describe('the benchmark', () => {
  it.each([
    ['', null],
    ['  ', null],
    ['1.5', 1.5],
    ['0', 0],
    ['-0.5', -0.5],
  ])('reads %j as %j, with no problem', (text, value) => {
    expect(benchmarkOf(text)).toEqual({ value, problem: null })
  })

  it.each(['high', '1.5x', 'Infinity', '1e999'])('refuses %j', (text) => {
    expect(benchmarkOf(text)).toEqual({ value: null, problem: 'The benchmark is a number, such as 1.5' })
  })
})

describe('the run fields sent', () => {
  it('carry no bar timeframe in per-second mode, and the one chosen in another', () => {
    const range = { from: '2026-10-19', to: '2026-10-28' }
    expect(fieldsOf(EMPTY_FORM, range, null)).toEqual({
      date_from: '2026-10-19',
      date_to: '2026-10-28',
      data_mode: 'per_second',
      bar_timeframe: null,
      fill_model: 'next_touch',
      fill_delay_seconds: 1,
      capital_paise: null,
      brokerage_plan_id: null,
      include_untrusted_days: false,
    })
    const form = { ...EMPTY_FORM, dataMode: 'ohlc' as const, barTimeframe: '5m', plan: '4', includeUntrusted: true }
    expect(fieldsOf(form, range, 100)).toMatchObject({
      data_mode: 'ohlc',
      bar_timeframe: '5m',
      capital_paise: 100,
      brokerage_plan_id: 4,
      include_untrusted_days: true,
    })
  })
})

describe('the DTE question (SPEC-6)', () => {
  const dte = { filters: { dte: [0, 1], weekdays: null, vix: null } }

  it('is asked of a DTE filter whose every leg is equity', () => {
    expect(needsDteAnswer(spec({ ...dte, legs: [EQUITY_LEG, EQUITY_LEG] }))).toBe(true)
  })

  it('is not asked with no filter, a leg with an expiry, or no leg', () => {
    expect(needsDteAnswer(spec({ legs: [EQUITY_LEG] }))).toBe(false)
    expect(needsDteAnswer(spec({ ...dte, legs: [EQUITY_LEG, FUTURE_LEG] }))).toBe(false)
    expect(needsDteAnswer(spec({ ...dte, legs: [] }))).toBe(false)
  })
})

describe('the fill delay', () => {
  it('sends whole seconds from 0 beside a bid-or-ask model, and nothing beside ltp or a bar', () => {
    expect(delayOf({ fillModel: 'next_touch', fillDelay: '5' })).toEqual({ seconds: 5, problem: null })
    expect(delayOf({ fillModel: 'same_touch', fillDelay: ' 0 ' })).toEqual({ seconds: 0, problem: null })
    expect(delayOf({ fillModel: 'ltp', fillDelay: '3' })).toEqual({ seconds: null, problem: null })
    expect(delayOf({ fillModel: 'next_bar_open', fillDelay: '' })).toEqual({ seconds: null, problem: null })
  })

  it('refuses a delay that is not a whole number of seconds from 0', () => {
    for (const text of ['', '-1', '1.5', 'two', '2147483648']) {
      expect(delayOf({ fillModel: 'next_touch', fillDelay: text }).problem).toBe(
        'The fill delay is a whole number of seconds, 0 or more',
      )
    }
  })

  it('makes a delay of 0 the same touch and any other the next touch after it', () => {
    expect(touchAfter('0')).toEqual({ fillDelay: '0', fillModel: 'same_touch' })
    expect(touchAfter('2')).toEqual({ fillDelay: '2', fillModel: 'next_touch' })
    const range = { from: '2026-10-19', to: '2026-10-28' }
    const delayed = { ...EMPTY_FORM, ...touchAfter('2') }
    expect(fieldsOf(delayed, range, null)).toMatchObject({ fill_model: 'next_touch', fill_delay_seconds: 2 })
    expect(fieldsOf({ ...EMPTY_FORM, fillModel: 'ltp' }, range, null).fill_delay_seconds).toBeNull()
  })

  it('gives a bid-or-ask model its own delay when it is chosen, and keeps the typed one beside the others', () => {
    expect(modelChosen('same_touch', '5')).toEqual({ fillModel: 'same_touch', fillDelay: '0' })
    expect(modelChosen('next_touch', '0')).toEqual({ fillModel: 'next_touch', fillDelay: '1' })
    expect(modelChosen('ltp', '5')).toEqual({ fillModel: 'ltp', fillDelay: '5' })
  })

  it('drops a kept brokerage plan that is no longer listed, once the plans are read', () => {
    const plan: PlanRow = {
      id: 7,
      name: 'the flat plan',
      instrument_kind: 'index_option',
      per_order_paise: 2000,
      pct: null,
      pct_ppb: null,
      cap_paise: null,
      effective_from: '2026-01-01',
      source: 'entered',
      verified: false,
      verified_ts: null,
      note: '',
    }
    expect(withPlansKnown({ ...EMPTY_FORM, plan: '7' }, [plan]).plan).toBe('7')
    expect(withPlansKnown({ ...EMPTY_FORM, plan: '9', capital: '5' }, [plan])).toEqual({ ...EMPTY_FORM, plan: '', capital: '5' })
    expect(withPlansKnown({ ...EMPTY_FORM, plan: '9' }, undefined).plan).toBe('9')
    expect(withPlansKnown(EMPTY_FORM, [])).toBe(EMPTY_FORM)
  })
})
