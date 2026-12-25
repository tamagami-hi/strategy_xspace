import { futuresKindOf, useFutures } from '../api/queries/replay'
import type { ReplayState } from '../api/types/replay'
import { TradeButtons, type TradeToggles } from '../chain/TradeButtons'
import { Reserved } from '../components/Reserved'
import { formatRupees } from '../format/rupees'
import { istSeconds, istTime } from '../format/time'
import { known } from '../format/unknown'
import { reachedBy } from '../replay/charts/daySeries'
import type { ChartSource } from '../replay/charts/source'
import { useDaySeries } from '../replay/charts/useDaySeries'
import { toneOf } from '../replay/tone'
import type { ReplaySession } from '../replay/useReplaySession'
import styles from '../styles/simulator.module.css'
import { type BookMoves, togglesOf } from './held'

const PAISE_PER_RUPEE = 100
const MINUTE_MS = 60_000
const SPOT = { kind: 'spot' } as const
const NO_FUTURE = 'No future is listed for this day'

type FutureToggles = (expiry: string) => TradeToggles

function lastAt(series: { ts: readonly number[]; value: readonly (number | null)[] } | undefined, ts: number) {
  if (series === undefined) {
    return undefined
  }
  const at = reachedBy(series.ts, ts) - 1
  const value = at < 0 ? null : series.value[at]
  return value === null ? null : Math.round(value * PAISE_PER_RUPEE)
}

function signed(paise: number) {
  return paise > 0 ? `+${formatRupees(paise)}` : formatRupees(paise)
}

function clockOf(ts: number) {
  return ts % MINUTE_MS === 0 ? istTime(ts) : istSeconds(ts)
}

function sinceText(change: number | null, firstTs: number | undefined) {
  return firstTs === undefined ? `${known(change, signed)}: the day holds no spot yet` : `${known(change, signed)} since ${clockOf(firstTs)}`
}

function Change({ session, spot }: { session: ReplaySession; spot: number | null }) {
  const read = useDaySeries(session, SPOT)
  const at = read.data?.value.findIndex((value) => value !== null) ?? -1
  const first = at < 0 ? null : (read.data?.value[at] ?? null)
  const open = first === null ? null : Math.round(first * PAISE_PER_RUPEE)
  const change = open === null || spot === null ? null : spot - open
  const text = read.isError ? 'change unknown: the day’s spot could not be read' : sinceText(change, at < 0 ? undefined : read.data?.ts[at])
  return (
    <Reserved until={read.isPending}>
      <span className={styles.change} data-tone={toneOf(change)}>
        {text}
      </span>
    </Reserved>
  )
}

function FuturePrice({ session, source, ts }: { session: ReplaySession; source: ChartSource; ts: number }) {
  const read = useDaySeries(session, source)
  const price = lastAt(read.data, ts)
  return <Reserved until={read.isPending}>{read.isError ? 'price unknown: its day could not be read' : known(price ?? null, formatRupees)}</Reserved>
}

function FutureRow({ expiry, source, session, ts, toggles }: { expiry: string; source: ChartSource; session: ReplaySession; ts: number; toggles: FutureToggles }) {
  return (
    <span className={styles.future}>
      <span>
        Future {expiry} <FuturePrice session={session} source={source} ts={ts} />
      </span>
      <TradeButtons name={`the ${expiry} future`} {...toggles(expiry)} />
    </span>
  )
}

function nearestOf<T extends { expiry: string | null }>(listed: readonly T[] | undefined, date: string) {
  return listed?.find((each) => each.expiry !== null && each.expiry >= date)
}

function CandleFuture({ session, ts, toggles }: { session: ReplaySession; ts: number; toggles: FutureToggles }) {
  const near = nearestOf(session.candleFutures, session.date)
  if (near === undefined) {
    return <span className={styles.muted}>{session.noFutures ? `No future: ${session.noFutures}` : NO_FUTURE}</span>
  }
  return <FutureRow expiry={near.expiry} source={{ kind: 'candle_future', expiry: near.expiry }} session={session} ts={ts} toggles={toggles} />
}

function ListedFuture({ session, ts, toggles }: { session: ReplaySession; ts: number; toggles: FutureToggles }) {
  const futures = useFutures(session.underlying, session.date, futuresKindOf(session))
  const near = nearestOf(futures.data, session.date)
  if (futures.isPending) {
    return <Reserved until>{'Future'}</Reserved>
  }
  if (near === undefined || near.expiry === null) {
    return <span className={styles.muted}>{NO_FUTURE}</span>
  }
  return <FutureRow expiry={near.expiry} source={{ kind: 'future', security: near }} session={session} ts={ts} toggles={toggles} />
}

function NearFuture({ session, ts, toggles }: { session: ReplaySession; ts: number; toggles: FutureToggles }) {
  return session.source === 'candles' ? <CandleFuture session={session} ts={ts} toggles={toggles} /> : <ListedFuture session={session} ts={ts} toggles={toggles} />
}

export function UnderlyingFacts({ session, state, moves }: { session: ReplaySession; state: ReplayState; moves: BookMoves }) {
  const spot = state.spot_paise
  const book = state.book ?? null
  const toggles = (expiry: string) => togglesOf(book, { kind: 'FUT', expiry }, moves)
  return (
    <div role="group" aria-label="The underlying" className={styles.facts}>
      <strong className={styles.name}>{session.underlying}</strong>
      <span className={styles.spot}>{session.noSpot ? `Spot unknown: ${session.noSpot}` : known(spot, formatRupees)}</span>
      {session.noSpot ? null : <Change session={session} spot={spot} />}
      <NearFuture session={session} ts={state.ts} toggles={toggles} />
      {session.sharePrices && <span className={styles.muted}>{session.sharePrices}</span>}
    </div>
  )
}
