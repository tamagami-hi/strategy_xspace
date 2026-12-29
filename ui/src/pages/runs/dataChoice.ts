import type { Catalogue } from '../../api/types'
import type { RunCandles, SetupSpec } from '../../api/types/runs'
import type { DataSides } from './dataGroups'
import { type Backing, tradedBy, underlyingOf } from './setup'

export type DataChoice = 'seconds' | 'minutes' | 'both'
export type CandlePath = '' | 'adverse' | 'low_first' | 'high_first'
export type CandleIv = '' | 'fyers' | 'black76' | 'black76_frames'
export type CandleDelta = 'black76' | 'fyers'
export type CandleEntryIv = 'own' | 'fyers'

export interface CandleForm {
  data: DataChoice
  barTimeframe: string
  candlePath: CandlePath
  candleSlippage: string
  candleIv: CandleIv
  candleDelta: CandleDelta
  candleEntryIv: CandleEntryIv
  otherDays: boolean
}

export const EMPTY_CANDLES: CandleForm = {
  data: 'seconds',
  barTimeframe: '',
  candlePath: '',
  candleSlippage: '',
  candleIv: '',
  candleDelta: 'black76',
  candleEntryIv: 'own',
  otherDays: false,
}

export const ONE_MINUTE = '1m'
export const TIMEFRAMES = [ONE_MINUTE, '3m', '5m', '10m', '15m', '30m', '60m']
export const CANDLE_PATHS: [Exclude<CandlePath, ''>, string][] = [
  ['adverse', 'adverse first: a lone sold leg meets its high before its low, a bought leg its low first; legs held together move with the spot, in the order worse for them'],
  ['low_first', "low first: the index's low before its high in every bar"],
  ['high_first', "high first: the index's high before its low in every bar"],
]
export function storedPath(path: string) {
  return path === 'colour' ? 'adverse' : path
}
export const CANDLE_IVS: [Exclude<CandleIv, ''>, string][] = [
  ['fyers', "FYERS' own IV at each close; entry rules looked at once a bar"],
  ['black76', 'Ours at each close; entry rules looked at once a bar'],
  ['black76_frames', 'Ours at the open, both extremes and the close; entry rules looked at each time'],
]
export const CANDLE_DELTAS: [CandleDelta, string][] = [
  ['black76', 'Ours (Black-76 on each close)'],
  ['fyers', "FYERS' own (2 decimals; ours in the gaps)"],
]
export function storedDelta(delta: string | undefined) {
  return delta ?? 'fyers'
}
export function deltaShown(candles: { delta?: string }) {
  const named = storedDelta(candles.delta)
  const shown = CANDLE_DELTAS.find(([value]) => value === named)
  return `Delta: ${shown ? shown[1] : named}`
}
export const CANDLE_ENTRY_IVS: [CandleEntryIv, string][] = [
  ['own', 'Ours, at the moment of the entry'],
  ['fyers', "FYERS' own, of the last closed minute"],
]
export function entryIvShown({ iv, entry_iv: named }: { iv: string | null; entry_iv?: string }) {
  const shown = CANDLE_ENTRY_IVS.find(([value]) => value === named)
  if (shown) {
    return `IV kept at each entry: ${shown[1]}`
  }
  return iv === null ? 'IV kept at each entry: none, since the run chose no IV form' : 'IV kept at each entry: as its IV form reads it'
}

export interface DataOffer {
  seconds: string | null
  minutes: string | null
}

const SECONDS_WHY = 'the archive cannot back this range'

export function minutesWhyNot(catalogue: Catalogue | undefined, spec: SetupSpec | undefined) {
  if (catalogue === undefined || spec === undefined) {
    return 'the catalogue is being read'
  }
  const { kind, name } = underlyingOf(spec)
  const entry = catalogue.underlyings.find((each) => each.kind === kind && each.name === name)
  if (entry === undefined || !(entry.sources ?? []).includes('minutes')) {
    return `no minute candles of ${name} in this range`
  }
  const read = entry.minute_instruments ?? []
  if (read.length === 0) {
    return `an ohlc run reads none of ${name}'s minute candles yet`
  }
  const missing = tradedBy(spec).filter((each) => !read.includes(each))
  return missing.length === 0 ? null : `an ohlc run reads only the ${read.join(' and ')} of ${name}'s minute candles, not its ${missing.join(' or ')}`
}

export function dataOffer(catalogue: Catalogue | undefined, spec: SetupSpec | undefined, found: Backing): DataOffer {
  return {
    seconds: found.backtestable ? null : SECONDS_WHY,
    minutes: minutesWhyNot(catalogue, spec),
  }
}

export function offerOver(asked: DataOffer, own: DataOffer, read: DataSides): DataOffer {
  return {
    seconds: !read.seconds && own.seconds === null ? null : asked.seconds,
    minutes: !read.minutes && own.minutes === null ? null : asked.minutes,
  }
}

export function bothWhyNot(offer: DataOffer) {
  return offer.seconds === null && offer.minutes === null ? null : 'needs both seconds and minutes'
}

export function offeredData(offer: DataOffer, withBoth: boolean): DataChoice[] {
  const offered: DataChoice[] = []
  if (offer.seconds === null) {
    offered.push('seconds')
  }
  if (offer.minutes === null) {
    offered.push('minutes')
  }
  if (withBoth && bothWhyNot(offer) === null) {
    offered.push('both')
  }
  return offered
}

export function chosenData(asked: DataChoice | undefined, offer: DataOffer, withBoth: boolean): DataChoice | null {
  const offered = offeredData(offer, withBoth)
  return asked !== undefined && offered.includes(asked) ? asked : (offered[0] ?? null)
}

export function fillsOther(offer: DataOffer, spec: SetupSpec | undefined) {
  return spec !== undefined && offer.seconds === null && offer.minutes === null
}

export function timeframesFor(oneMinuteOnly: string | null | undefined) {
  return oneMinuteOnly ? [ONE_MINUTE] : TIMEFRAMES
}

export function coarseRefused(oneMinuteOnly: string | null | undefined) {
  return oneMinuteOnly ? `3m to 60m are not offered: ${oneMinuteOnly}, which a 3m to 60m ohlc run does not walk` : null
}

export function timeframeOf(form: Pick<CandleForm, 'barTimeframe'>, oneMinuteOnly: string | null | undefined) {
  return timeframesFor(oneMinuteOnly).includes(form.barTimeframe) ? form.barTimeframe : ''
}

export function slippageOf(text: string) {
  const trimmed = text.trim()
  const paise = Number(trimmed)
  return /^\d+$/.test(trimmed) && Number.isSafeInteger(paise) && paise <= 4_294_967_295 ? paise : null
}

export function candleProblems(form: CandleForm, oneMinuteOnly: string | null | undefined) {
  const problems: string[] = []
  if (timeframeOf(form, oneMinuteOnly) === '') {
    problems.push('Choose the bar timeframe')
  }
  if (form.candlePath === '') {
    problems.push('Choose the candle path')
  }
  if (slippageOf(form.candleSlippage) === null) {
    problems.push('The candle slippage is a whole number of paise, 0 or more')
  }
  if (form.candleIv === '') {
    problems.push('Choose the IV form')
  }
  return problems
}

export function candlesOf(form: CandleForm): RunCandles | null {
  const slippage = slippageOf(form.candleSlippage)
  if (form.candlePath === '' || form.candleIv === '' || slippage === null) {
    return null
  }
  return {
    path: form.candlePath,
    slippage_paise: slippage,
    iv: form.candleIv,
    delta: form.candleDelta,
    entry_iv: form.candleEntryIv,
  }
}
