import { useContext, useId, useState } from 'react'
import type { UnderlyingEntry } from '../api/types'
import styles from '../styles/builder.module.css'
import { legInstruments, missingInstrument } from './catalogue'
import type { LegDraft, ReentryKind } from './draft'
import { Chips, Choose, FieldContext, Numeric } from './fields'
import { LegRisk } from './LegRisk'
import { LegStrike } from './LegStrike'
import { ALONE_WHY } from './OneAtATimeFields'
import { legHolds } from './plainLeg'

const MOMENTA = [
  ['none', 'none'],
  ['pct_up', '% up'],
  ['pct_down', '% down'],
  ['points_up', '₹ up'],
  ['points_down', '₹ down'],
] as const

const SLOTS = [
  ['current', 'current'],
  ['mid', 'mid'],
  ['far', 'far'],
] as const

export const REENTRIES: readonly (readonly [ReentryKind, string])[] = [
  ['re_cost', 'at cost'],
  ['re_cost_reverse', 'at cost, reversed'],
  ['re_asap', 'at once'],
  ['re_asap_reverse', 'at once, reversed'],
  ['re_momentum', 'on momentum'],
  ['re_momentum_reverse', 'on momentum, reversed'],
]

export const REENTRY_ON = [
  ['stop_loss', 'the stop-loss'],
  ['target', 'the target'],
  ['both', 'either'],
] as const

const OPENED_BY = ['risk', 'reentry', 'momentum', 'on_stop_loss', 'on_target']

export interface RowProps {
  draft: LegDraft
  title: string
  path: string
  lazyIds: string[]
  entry: UnderlyingEntry | undefined
  momentumAsked: boolean
  alone: boolean
  change: (patch: Partial<LegDraft>) => void
  remove: () => void
}

function Instrument({ draft, entry, change, path }: Pick<RowProps, 'draft' | 'entry' | 'change' | 'path'>) {
  const missing = missingInstrument(entry, draft.instrument)
  return (
    <>
      <Choose
        label="Instrument"
        value={draft.instrument}
        options={legInstruments(entry, draft.instrument)}
        onChange={(instrument) => change({ instrument })}
        path={`${path}/instrument`}
      />
      {draft.instrument === 'option' && (
        <Choose label="Option" value={draft.side} options={[['CE', 'CE'], ['PE', 'PE']]} onChange={(side) => change({ side })} />
      )}
      {draft.instrument === 'future' && <Choose label="Future" value={draft.slot} options={SLOTS} onChange={(slot) => change({ slot })} />}
      {missing && <p className={styles.problem}>{missing}</p>}
    </>
  )
}

function Reentry({ draft, change, path, alone }: Pick<RowProps, 'draft' | 'change' | 'path' | 'alone'>) {
  const words = REENTRIES.find(([kind]) => kind === draft.reentryKind)?.[1]
  return (
    <>
      <Choose
        label="Re-entry"
        value={draft.reentryKind}
        options={[['none', 'none'], ...REENTRIES]}
        onChange={(reentryKind) => change({ reentryKind })}
        path={`${path}/reentry/type`}
        disabled={alone}
      />
      {draft.reentryKind !== 'none' && (
        <>
          <Choose label="Re-enters after" value={draft.reentryOn} options={REENTRY_ON} onChange={(reentryOn) => change({ reentryOn })} />
          <Numeric label={`Re-entries ${words}`} value={draft.reentries} onChange={(reentries) => change({ reentries })} path={`${path}/reentry/max_count`} />
        </>
      )}
    </>
  )
}

function Opened({ draft, path, lazyIds, change, alone }: Pick<RowProps, 'draft' | 'path' | 'lazyIds' | 'change' | 'alone'>) {
  const links = lazyIds.filter((id) => id !== draft.id)
  return (
    <>
      <LegRisk draft={draft} change={change} path={`${path}/risk`} />
      <div className={styles.row}>
        <Reentry draft={draft} change={change} path={path} alone={alone} />
        <Choose label="Momentum" value={draft.momentum} options={MOMENTA} onChange={(momentum) => change({ momentum })} path={`${path}/momentum`} />
        {draft.momentum !== 'none' && (
          <Numeric label="Momentum value" value={draft.momentumValue} onChange={(momentumValue) => change({ momentumValue })} path={`${path}/momentum/value`} />
        )}
      </div>
      {links.length > 0 && (
        <div className={styles.row}>
          <Chips label="On stop-loss, opens" all={links} chosen={draft.onStopLazy} onChange={(onStopLazy) => change({ onStopLazy })} disabled={alone} />
          <Chips label="On target, opens" all={links} chosen={draft.onTargetLazy} onChange={(onTargetLazy) => change({ onTargetLazy })} disabled={alone} />
        </div>
      )}
      {alone && <p className={styles.note}>{ALONE_WHY}</p>}
    </>
  )
}

function useRefusedHere(path: string) {
  const { issues } = useContext(FieldContext)
  return issues.some((issue) => OPENED_BY.some((part) => issue.path?.startsWith(`${path}/${part}`)))
}

export function LegRow({ draft, title, path, lazyIds, entry, momentumAsked, alone, change, remove }: RowProps) {
  const [chosen, setChosen] = useState<boolean | null>(null)
  const refused = useRefusedHere(path)
  const open = chosen ?? (refused || momentumAsked)
  const id = useId()
  return (
    <div role="group" aria-label={title} className={styles.leg}>
      <div className={styles.legLine}>
        <span className={styles.legName}>{draft.id}</span>
        <Choose label="Action" value={draft.action} options={[['sell', 'sell'], ['buy', 'buy']]} onChange={(action) => change({ action })} />
        <Instrument draft={draft} entry={entry} change={change} path={path} />
        <Numeric label="Lots" value={draft.lots} onChange={(lots) => change({ lots })} path={`${path}/lots`} />
        {draft.instrument === 'option' && <LegStrike draft={draft} change={change} path={`${path}/strike`} />}
      </div>
      <div className={styles.legFoot}>
        <span className={styles.note}>{legHolds(draft)}</span>
        <button type="button" data-variant="ghost" aria-expanded={open} aria-controls={id} onClick={() => setChosen(!open)}>
          Stops, targets and re-entry
        </button>
        <button type="button" data-variant="ghost" onClick={remove}>
          Remove {title.toLowerCase()}
        </button>
      </div>
      <div id={id} className={styles.legBody} hidden={!open}>
        <Opened draft={draft} path={path} lazyIds={lazyIds} change={change} alone={alone} />
      </div>
    </div>
  )
}
