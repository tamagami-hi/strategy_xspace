import { useEffect, useState } from 'react'
import { useInstruments } from '../../api/queries/replay'
import type { CandleFuture, Instrument } from '../../api/types/replay'
import { ReadFailure } from '../../components/ReadFailure'
import { instrumentName } from '../../format/instrument'
import { strikeText } from '../../format/strike'
import styles from '../../styles/replayCharts.module.css'
import { BookPicker } from './BookPicker'
import type { ConditionChart } from './paneLevels'
import { type ChartSource, isStrikeKind, ivSource, legSource, nearestStrike, sourceKey, sourceName } from './source'

const SECURITY = 'security'
const FUTURE = 'future '
const CANDLE_FUTURE = 'candle_future '
const CONDITION = 'condition:'
const STRADDLES: [string, string][] = [
  ['atm_straddle', 'ATM straddle'],
  ['straddle', 'Straddle at a strike'],
]
const OPTIONS: [string, string][] = [
  ['ce', 'CE at a strike'],
  ['pe', 'PE at a strike'],
]
const VOLATILITIES: [string, string][] = [
  ['atm_iv', 'ATM IV'],
  ['ce_iv', 'CE IV at a strike'],
  ['pe_iv', 'PE IV at a strike'],
]
const NO_CHAIN = 'no option chain on a stock'
const NO_CANDLE_FUTURE = 'no future on a candle day'
const NO_OTHER_ON_CANDLES = 'Another security, not on a candle day'

const SIDES = { sell: '\u25bc Sell', buy: '\u25b2 Buy' } as const

export interface LegChoice {
  leg: number
  instrument: Instrument
  sold: boolean
}

function legOptions(legs: readonly LegChoice[]) {
  return legs.flatMap(({ leg, instrument, sold }) =>
    [legSource(instrument), ivSource(instrument)].flatMap((source) =>
      source === null ? [] : [{ key: `${leg} ${sourceKey(source)}`, leg, source, side: sold ? ('sell' as const) : ('buy' as const) }],
    ),
  )
}

function SecuritySearch({
  underlying,
  date,
  chosen,
  onChosen,
}: {
  underlying: string
  date: string
  chosen: Instrument | null
  onChosen: (security: Instrument) => void
}) {
  const [named, setNamed] = useState(underlying)
  const [search, setSearch] = useState('')
  const found = useInstruments(named, search, date)
  const others = (found.data?.items ?? []).filter((each) => each.key !== chosen?.key)
  const offered = chosen ? [chosen, ...others] : others
  return (
    <>
      <input
        type="text"
        aria-label="Underlying to search"
        placeholder="Underlying"
        value={named}
        onChange={(event) => setNamed(event.target.value.toUpperCase())}
      />
      <input
        type="search"
        aria-label="Find a security"
        placeholder="Find a security"
        value={search}
        onChange={(event) => setSearch(event.target.value)}
      />
      <select
        aria-label="Security"
        value={chosen === null ? '' : chosen.key}
        onChange={(event) => {
          const security = offered.find((each) => each.key === event.target.value)
          if (security) {
            onChosen(security)
          }
        }}
      >
        <option value="" disabled>
          {offered.length === 0 ? 'type two letters' : 'choose one'}
        </option>
        {offered.map((each) => (
          <option key={each.key} value={each.key}>
            {instrumentName(each)}
          </option>
        ))}
      </select>
      <ReadFailure what="The securities" query={found} />
    </>
  )
}

function chosenOf(source: ChartSource, searching: boolean) {
  if (searching) {
    return SECURITY
  }
  if (source.kind === 'condition') {
    return `${CONDITION}${source.key}`
  }
  if (source.kind === 'candle_future') {
    return `${CANDLE_FUTURE}${source.expiry}`
  }
  return source.kind === 'future' ? `${FUTURE}${source.security.key}` : source.kind
}

function ChainGroup({ label, chained, noChain, options }: { label: string; chained: boolean; noChain: string | null; options: [string, string][] }) {
  return (
    <optgroup label={chained ? label : `${label}, ${noChain ?? NO_CHAIN}`}>
      {options.map(([value, text]) => (
        <option key={value} value={value} disabled={!chained}>
          {text}
        </option>
      ))}
    </optgroup>
  )
}

function CandleFutureGroup({ underlying, held, none }: { underlying: string; held: readonly CandleFuture[]; none: string | null }) {
  return (
    <optgroup label="Futures">
      {held.length === 0 && (
        <option value="" disabled>
          {none ?? NO_CANDLE_FUTURE}
        </option>
      )}
      {held.map(({ expiry }) => (
        <option key={expiry} value={`${CANDLE_FUTURE}${expiry}`}>
          {sourceName({ kind: 'candle_future', expiry }, underlying)}
        </option>
      ))}
    </optgroup>
  )
}

function FutureGroup({ futures }: { futures: readonly Instrument[] }) {
  return (
    <optgroup label="Futures">
      {futures.length === 0 && (
        <option value="" disabled>
          no future of the day
        </option>
      )}
      {futures.map((each) => (
        <option key={each.key} value={`${FUTURE}${each.key}`}>
          {instrumentName(each)}
        </option>
      ))}
    </optgroup>
  )
}

export function SourcePicker({
  source,
  underlying,
  date,
  strikes,
  spot,
  legs,
  chained,
  candles = false,
  noChain = null,
  futures,
  candleFutures = [],
  noFutures = null,
  strategy = false,
  conditions = [],
  books = [],
  pricedOnly = false,
  onSource,
}: {
  source: ChartSource
  underlying: string
  date: string
  strikes: readonly number[]
  spot: number | null
  legs: readonly LegChoice[]
  chained: boolean
  candles?: boolean
  noChain?: string | null
  futures: readonly Instrument[]
  candleFutures?: readonly CandleFuture[]
  noFutures?: string | null
  strategy?: boolean
  conditions?: readonly ConditionChart[]
  books?: readonly number[]
  pricedOnly?: boolean
  onSource: (source: ChartSource) => void
}) {
  const [asking, setAsking] = useState(false)
  const nearest = nearestStrike(strikes, spot)
  const atm = spot === null ? null : nearest
  const offered = legOptions(legs)
  const key = sourceKey(source)
  const searching = asking || source.kind === SECURITY
  useEffect(() => setAsking(false), [key])
  const chosen = chosenOf(source, searching)
  const pick = (value: string) => {
    const picked = offered.find((each) => each.key === value)
    const future = futures.find((each) => `${FUTURE}${each.key}` === value)
    const condition = conditions.find((each) => `${CONDITION}${each.key}` === value)
    const dated = candleFutures.find((each) => `${CANDLE_FUTURE}${each.expiry}` === value)
    setAsking(value === SECURITY)
    if (picked) {
      onSource(picked.source)
    } else if (condition) {
      onSource({ kind: 'condition', key: condition.key, label: condition.label })
    } else if (dated) {
      onSource({ kind: 'candle_future', expiry: dated.expiry })
    } else if (future) {
      onSource({ kind: 'future', security: future })
    } else if (isStrikeKind(value)) {
      const strike = 'strike' in source ? source.strike : nearest
      if (strike !== null) {
        onSource({ kind: value, strike })
      }
    } else if (value === 'spot' || value === 'vix' || value === 'atm_straddle' || value === 'atm_iv' || value === 'strategy_mtm') {
      onSource({ kind: value })
    }
  }
  return (
    <>
      <select aria-label="Chart of" value={chosen} onChange={(event) => pick(event.target.value)}>
        <optgroup label="Underlying">
          {!pricedOnly && <option value="spot">{sourceName({ kind: 'spot' }, underlying)}</option>}
          <option value="vix">India VIX</option>
        </optgroup>
        {!pricedOnly &&
          (candles ? <CandleFutureGroup underlying={underlying} held={candleFutures} none={noFutures} /> : <FutureGroup futures={futures} />)}
        <ChainGroup label="Straddle" chained={chained} noChain={noChain} options={STRADDLES} />
        <ChainGroup label="Option" chained={chained} noChain={noChain} options={OPTIONS} />
        <ChainGroup label={candles ? 'Implied volatility, worked from minutes' : 'Implied volatility'} chained={chained} noChain={noChain} options={VOLATILITIES} />
        {strategy && (
          <optgroup label="The strategy">
            <option value="strategy_mtm">{sourceName({ kind: 'strategy_mtm' }, underlying)}</option>
            {conditions.map((each) => (
              <option key={each.key} value={`${CONDITION}${each.key}`}>
                {each.label}
              </option>
            ))}
          </optgroup>
        )}
        {offered.length > 0 && (
          <optgroup label="The strategy's legs">
            {offered.map((each) => (
              <option key={each.key} value={each.key} data-side={each.side} className={each.side === 'sell' ? styles.legSold : styles.legBought}>
                {`${SIDES[each.side]} \u00b7 Leg ${each.leg + 1}: ${sourceName(each.source, underlying)}`}
              </option>
            ))}
          </optgroup>
        )}
        {!pricedOnly && (
          <optgroup label="Elsewhere">
            <option value={SECURITY} disabled={candles}>
              {candles ? NO_OTHER_ON_CANDLES : 'Another security'}
            </option>
          </optgroup>
        )}
      </select>
      {'strike' in source && !searching && (
        <select
          aria-label="Strike"
          className={styles.strike}
          value={source.strike}
          onChange={(event) => onSource({ kind: source.kind, strike: Number(event.target.value) })}
        >
          {strikes.map((strike) => (
            <option key={strike} value={strike}>
              {strike === atm ? `${strikeText(strike)} ATM` : strikeText(strike)}
            </option>
          ))}
        </select>
      )}
      <BookPicker source={source} books={books} onSource={onSource} />
      {searching && (
        <SecuritySearch
          underlying={underlying}
          date={date}
          chosen={source.kind === SECURITY ? source.security : null}
          onChosen={(security) => onSource({ kind: SECURITY, security })}
        />
      )}
    </>
  )
}
