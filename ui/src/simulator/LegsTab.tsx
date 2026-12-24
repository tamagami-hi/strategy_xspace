import { useId, useState } from 'react'
import { useClearLegRules, useSetLegRules } from '../api/queries/book'
import type { BookLeg, LegRulesAsked, LegRuleState, LevelAsked, ManualBook } from '../api/types/book'
import { ChevronDownIcon } from '../components/icons'
import { Problems } from '../pages/admin/Problems'
import styles from '../styles/simulatorLegs.module.css'
import { bookName } from './bookNames'
import { LegRulesForm } from './LegRulesForm'
import { READINGS_WHY, actedWords, closeWords, distanceWords, eventWords, reentryWords, stopWords, targetWords, trailWords } from './legWords'
import { NOTHING_PLACED } from './PayoffTab'

interface LegsTabProps {
  id: string
  underlying: string
  book: ManualBook | null
  spot: number | null
  candles: boolean
}

function away(level: LevelAsked | null, state: LegRuleState, held: BookLeg, spot: number | null, stop: boolean) {
  if (level === null) {
    return null
  }
  const premium = stop ? state.stop_paise : state.target_paise
  const onSpot = stop ? state.stop_underlying_paise : state.target_underlying_paise
  if (level.type === 'underlying') {
    return distanceWords('underlying', onSpot, spot, held.entry_paise)
  }
  return distanceWords(level.type, premium, held.ltp_paise, held.entry_paise)
}

function Readings({ leg }: { leg: BookLeg }) {
  const readings = leg.readings
  if (readings === null || readings === undefined) {
    return null
  }
  return (
    <dl className={styles.readings} aria-label={`Readings of leg ${leg.id}`}>
      <dt>Stop</dt>
      <dd>{actedWords(readings.stop)}</dd>
      <dd>{closeWords(readings.stop)}</dd>
      <dt>Target</dt>
      <dd>{actedWords(readings.target)}</dd>
      <dd>{closeWords(readings.target)}</dd>
    </dl>
  )
}

interface LegCardProps {
  id: string
  underlying: string
  leg: BookLeg
  chain: BookLeg[]
  spot: number | null
}

function LegCard({ id, underlying, leg, chain, spot }: LegCardProps) {
  const [problem, setProblem] = useState<Error | null>(null)
  const [open, setOpen] = useState(false)
  const settings = useId()
  const set = useSetLegRules()
  const clear = useClearLegRules()
  const rules: LegRulesAsked | null = leg.risk ?? null
  const state = leg.rules ?? null
  const held = chain.find((each) => each.id === state?.leg) ?? leg
  const saved = (asked: LegRulesAsked) => {
    setProblem(null)
    set.mutateAsync({ id, leg: leg.id, rules: asked }).catch(setProblem)
  }
  const cleared = () => {
    setProblem(null)
    clear.mutateAsync({ id, leg: leg.id }).catch(setProblem)
  }
  const side = leg.side === 'buy' ? 'Bought' : 'Sold'
  const lots = leg.entered_lots === 1 ? '1 lot' : `${leg.entered_lots} lots`
  const name = `Leg ${leg.id}: ${side} ${lots} of ${bookName(underlying, leg.instrument)}`
  const shown = [leg, ...chain.filter((each) => each.made_by?.leg === leg.id)]
  return (
    <li className={styles.leg} aria-label={name}>
      <strong>{name}</strong>
      {state !== null && rules !== null && (
        <div className={styles.state} aria-label={`State of leg ${leg.id}`}>
          <span>{[stopWords(state, rules.risk.stop_loss), away(rules.risk.stop_loss, state, held, spot, true)].filter(Boolean).join(', ')}</span>
          <span>{[targetWords(state, rules.risk.target), away(rules.risk.target, state, held, spot, false)].filter(Boolean).join(', ')}</span>
          <span>{trailWords(rules.risk)}</span>
          <span>{reentryWords(state)}</span>
          {state.events.length > 0 && (
            <ul aria-label={`Rule exits and re-entries of leg ${leg.id}`}>
              {state.events.map((event) => (
                <li key={`${event.ts}-${event.kind}-${event.leg ?? ''}`}>{eventWords(event)}</li>
              ))}
            </ul>
          )}
        </div>
      )}
      {shown.map((each) => (
        <Readings key={each.id} leg={each} />
      ))}
      <button
        type="button"
        data-variant="ghost"
        className={styles.fold}
        aria-label={`Settings of leg ${leg.id}`}
        aria-expanded={open}
        aria-controls={settings}
        onClick={() => setOpen(!open)}
      >
        Settings
        <ChevronDownIcon />
      </button>
      <div id={settings} hidden={!open}>
        <LegRulesForm key={JSON.stringify(rules)} leg={leg.id} rules={rules} pending={set.isPending || clear.isPending} onSave={saved} onClear={cleared} />
        <Problems error={problem} />
      </div>
    </li>
  )
}

export function LegsTab({ id, underlying, book, spot, candles }: LegsTabProps) {
  const legs = book?.legs ?? []
  const roots = legs.filter((leg) => leg.made_by === null || leg.made_by === undefined)
  if (roots.length === 0) {
    return <p className={styles.note}>{NOTHING_PLACED}</p>
  }
  return (
    <div className={styles.tab}>
      {candles && <p className={styles.note}>{READINGS_WHY}</p>}
      <ul aria-label="Legs and their rules" className={styles.legs}>
        {roots.map((leg) => (
          <LegCard key={leg.id} id={id} underlying={underlying} leg={leg} chain={legs} spot={spot} />
        ))}
      </ul>
    </div>
  )
}
