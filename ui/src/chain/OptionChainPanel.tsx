import { useState } from 'react'
import { useChain, useIndexDays } from '../api/queries/market'
import type { Chain, MarketDay } from '../api/types/market'
import { Refusal } from '../builder/DocumentParts'
import { type Draft, type LegDraft, seconds } from '../builder/draft'
import { Text } from '../builder/fields'
import { DayOption } from '../components/ExpiryMark'
import { counted } from '../format/counts'
import { formatRupees } from '../format/rupees'
import { istSeconds } from '../format/time'
import { UNKNOWN } from '../format/unknown'
import styles from '../styles/builder.module.css'
import { type ChainPick, ChainTable, type OptionSide } from './ChainTable'
import { ruleChoices } from './rules'
import { failedFirst } from '../components/ReadFailure'
import { ReadAgain } from '../components/ReadAgain'

export type AddLeg = (side: OptionSide, patch: Partial<LegDraft>) => void

function dayText(day: MarketDay) {
  if (!day.axis_trusted) {
    return `${day.date}, untrusted strike axis`
  }
  const captured = day.seconds === null ? '' : `, ${counted(day.seconds, 'seconds')}`
  return `${day.date}${captured}, expiry ${day.expiry ?? UNKNOWN}`
}

function offered(days: MarketDay[]) {
  return days
    .filter((day) => day.seconds !== 0)
    .toSorted((left, right) => right.date.localeCompare(left.date))
}

function KeepAs({
  chain,
  pick,
  selection,
  pickedOn,
  onLeg,
  onCancel,
}: {
  chain: Chain
  pick: ChainPick
  selection: Draft['selectionPrice']
  pickedOn: string
  onLeg: AddLeg
  onCancel: () => void
}) {
  return (
    <div role="group" aria-label="Keep the pick as" className={styles.keepAs}>
      <p>
        {pick.side} {formatRupees(pick.strikePaise)} at {pickedOn.replace('T', ' ')}: keep it as
      </p>
      {ruleChoices(chain, pick, selection, pickedOn).map(({ text, patch, why }) => (
        <div key={text} className={styles.row}>
          <button type="button" disabled={patch === null} onClick={() => patch && onLeg(pick.side, patch)}>
            {text}
          </button>
          {why && <span className={styles.note}>{why}</span>}
        </div>
      ))}
      <div className={styles.row}>
        <button type="button" onClick={onCancel}>
          Cancel
        </button>
      </div>
    </div>
  )
}

function ChainAt({
  underlying,
  date,
  second,
  selection,
  pickSecond,
  onLeg,
}: {
  underlying: string
  date: string
  second: string
  selection: Draft['selectionPrice']
  pickSecond: (second: string) => void
  onLeg: AddLeg
}) {
  const asked = seconds(second)
  const chain = useChain(underlying, date, asked)
  const [pick, setPick] = useState<ChainPick | null>(null)
  const answered = chain.data ? istSeconds(chain.data.ts) : null
  return (
    <>
      <Text
        label="Second"
        type="time"
        value={answered ?? second}
        onChange={(chosen) => {
          setPick(null)
          pickSecond(chosen)
        }}
      />
      {answered !== null && answered !== asked && (
        <p className={styles.note}>{asked} was not captured: this is the latest second before it.</p>
      )}
      {chain.isPending && asked !== '' && <p className={styles.note}>Reading the chain…</p>}
      {failedFirst(chain) ? <Refusal error={chain.error} /> : <ReadAgain what="The chain" query={chain} />}
      {chain.data && (
        <>
          <ChainTable chain={chain.data} onPick={setPick} />
          {pick && (
            <KeepAs
              chain={chain.data}
              pick={pick}
              selection={selection}
              pickedOn={`${date}T${answered}`}
              onLeg={(side, patch) => {
                setPick(null)
                onLeg(side, patch)
              }}
              onCancel={() => setPick(null)}
            />
          )}
        </>
      )}
    </>
  )
}

export function OptionChainPanel({
  underlying,
  selection,
  firstSecond,
  onLeg,
}: {
  underlying: string
  selection: Draft['selectionPrice']
  firstSecond: string
  onLeg: AddLeg
}) {
  const days = useIndexDays(underlying)
  const [chosen, setChosen] = useState('')
  const [second, setSecond] = useState(firstSecond)
  if (days.isPending) {
    return <p className={styles.note}>Reading the days…</p>
  }
  if (days.data === undefined) {
    return <Refusal error={days.error} />
  }
  const listed = offered(days.data.days)
  const date = chosen || (listed.find((day) => day.axis_trusted)?.date ?? '')
  if (date === '') {
    return <p className={styles.note}>The archive holds no day of {underlying} to pick from.</p>
  }
  return (
    <div className={styles.chainPanel}>
      <ReadAgain what="The days" query={days} />
      <p className={styles.note}>Click a price to add a leg. Premiums read at the strategy's {selection === 'ltp' ? 'LTP' : 'mid'}.</p>
      <label>
        Day
        <select value={date} onChange={(event) => setChosen(event.target.value)}>
          {listed.map((day) => (
            <DayOption key={day.date} date={day.date} expiry={day.expiry} text={dayText(day)} disabled={!day.axis_trusted} />
          ))}
        </select>
      </label>
      <ChainAt key={date} underlying={underlying} date={date} second={second} selection={selection} pickSecond={setSecond} onLeg={onLeg} />
    </div>
  )
}
