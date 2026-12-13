import { useFutures } from '../api/queries/replay'
import type { OrderAsked } from '../api/types/book'
import type { Instrument, ReplayState } from '../api/types/replay'
import { TradeButtons } from '../chain/TradeButtons'
import { Reserved } from '../components/Reserved'
import { formatRupees } from '../format/rupees'
import { istSeconds, istTime } from '../format/time'
import { known } from '../format/unknown'
import { reachedBy } from '../replay/charts/daySeries'
import { useDaySeries } from '../replay/charts/useDaySeries'
import { toneOf } from '../replay/tone'
import type { ReplaySession } from '../replay/useReplaySession'
import styles from '../styles/simulator.module.css'

const PAISE_PER_RUPEE = 100
const MINUTE_MS = 60_000
const SPOT = { kind: 'spot' } as const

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

function FuturePrice({ session, future, ts }: { session: ReplaySession; future: Instrument; ts: number }) {
  const read = useDaySeries(session, { kind: 'future', security: future })
  const price = lastAt(read.data, ts)
  return <Reserved until={read.isPending}>{read.isError ? 'price unknown: its day could not be read' : known(price ?? null, formatRupees)}</Reserved>
}

function NearFuture({ session, ts, onOrder }: { session: ReplaySession; ts: number; onOrder: (order: OrderAsked) => void }) {
  const futures = useFutures(session.underlying, session.date)
  const near = futures.data?.find((each) => each.expiry !== null && each.expiry >= session.date)
  if (futures.isPending) {
    return <Reserved until>{'Future'}</Reserved>
  }
  if (near === undefined || near.expiry === null) {
    return <span className={styles.muted}>No future is listed for this day</span>
  }
  const expiry = near.expiry
  return (
    <span className={styles.future}>
      <span>
        Future {expiry}{' '}
        {session.source === 'candles' ? (
          <span className={styles.muted}>priced when ordered</span>
        ) : (
          <FuturePrice session={session} future={near} ts={ts} />
        )}
      </span>
      <TradeButtons
        name={`the ${expiry} future`}
        onTrade={(side, lots) => onOrder({ instrument: { kind: 'FUT', expiry }, side, lots })}
      />
    </span>
  )
}

export function UnderlyingFacts({ session, state, onOrder }: { session: ReplaySession; state: ReplayState; onOrder: (order: OrderAsked) => void }) {
  const spot = state.spot_paise
  return (
    <div role="group" aria-label="The underlying" className={styles.facts}>
      <strong className={styles.name}>{session.underlying}</strong>
      <span className={styles.spot}>{known(spot, formatRupees)}</span>
      <Change session={session} spot={spot} />
      <NearFuture session={session} ts={state.ts} onOrder={onOrder} />
    </div>
  )
}
