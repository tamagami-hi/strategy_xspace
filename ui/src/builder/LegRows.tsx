import { useState } from 'react'
import { useUnderlyings } from '../api/queries/strategies'
import type { Problem, UnderlyingEntry } from '../api/types'
import { type AddLeg, OptionChainPanel } from '../chain/OptionChainPanel'
import styles from '../styles/builder.module.css'
import { legInstruments, missingInstrument } from './catalogue'
import { type Draft, type LegDraft, type ReentryKind, boundName, leg, nextLegId, withoutLeg } from './draft'
import { Chips, Choose, Numeric, Section } from './fields'
import { LegRisk } from './LegRisk'
import { LegStrike } from './LegStrike'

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

interface RowProps {
  draft: LegDraft
  title: string
  path: string
  lazyIds: string[]
  entry: UnderlyingEntry | undefined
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

function Reentry({ draft, change, path }: Pick<RowProps, 'draft' | 'change' | 'path'>) {
  const words = REENTRIES.find(([kind]) => kind === draft.reentryKind)?.[1]
  return (
    <>
      <Choose label="Re-entry" value={draft.reentryKind} options={REENTRIES} onChange={(reentryKind) => change({ reentryKind })} path={`${path}/reentry/type`} />
      <Choose label="Re-enters after" value={draft.reentryOn} options={REENTRY_ON} onChange={(reentryOn) => change({ reentryOn })} />
      <Numeric label={`Re-entries ${words}`} value={draft.reentries} onChange={(reentries) => change({ reentries })} path={`${path}/reentry/max_count`} />
    </>
  )
}

function LegRow({ draft, title, path, lazyIds, entry, change, remove }: RowProps) {
  const links = lazyIds.filter((id) => id !== draft.id)
  return (
    <div role="group" aria-label={title} className={styles.leg}>
      <div className={styles.row}>
        <span className={styles.note}>{draft.id}</span>
        <Choose label="Action" value={draft.action} options={[['sell', 'sell'], ['buy', 'buy']]} onChange={(action) => change({ action })} />
        <Instrument draft={draft} entry={entry} change={change} path={path} />
        <Numeric label="Lots" value={draft.lots} onChange={(lots) => change({ lots })} path={`${path}/lots`} />
        {draft.instrument === 'option' && <LegStrike draft={draft} change={change} path={`${path}/strike`} />}
      </div>
      <LegRisk draft={draft} change={change} path={`${path}/risk`} />
      <div className={styles.row}>
        <Reentry draft={draft} change={change} path={path} />
        <Choose label="Momentum" value={draft.momentum} options={MOMENTA} onChange={(momentum) => change({ momentum })} path={`${path}/momentum`} />
        {draft.momentum !== 'none' && (
          <Numeric label="Momentum value" value={draft.momentumValue} onChange={(momentumValue) => change({ momentumValue })} path={`${path}/momentum/value`} />
        )}
      </div>
      {links.length > 0 && (
        <div className={styles.row}>
          <Chips label="On stop-loss, opens" all={links} chosen={draft.onStopLazy} onChange={(onStopLazy) => change({ onStopLazy })} />
          <Chips label="On target, opens" all={links} chosen={draft.onTargetLazy} onChange={(onTargetLazy) => change({ onTargetLazy })} />
        </div>
      )}
      <div className={styles.row}>
        <button type="button" onClick={remove}>
          Remove {title.toLowerCase()}
        </button>
      </div>
    </div>
  )
}

function changedLegs(list: LegDraft[], index: number, patch: Partial<LegDraft>) {
  return list.map((each, at) => (at === index ? { ...each, ...patch } : each))
}

function waitPatch(draft: Draft, patch: Partial<LegDraft>): Partial<Draft> {
  if (patch.momentum === undefined || patch.momentum === 'none') {
    return {}
  }
  return draft.entryKind === 'at_time' ? { entry: 'between', entryKind: 'momentum' } : { entry: 'between' }
}

function firstSecond(draft: Draft) {
  const second = draft.entry === 'at' ? draft.at : draft.from
  return boundName(second) === null ? second : ''
}

export function LegRows({
  draft,
  update,
  issues,
}: {
  draft: Draft
  update: (patch: Partial<Draft>) => void
  issues: Problem[]
}) {
  const catalogue = useUnderlyings()
  const entry = catalogue.data?.underlyings.find((each) => each.name === draft.underlying)
  const lazyIds = draft.lazyLegs.map((each) => each.id)
  const [chainShown, setChainShown] = useState(false)
  const hasChain = entry?.instruments.some((each) => each.instrument === 'options') === true
  const addPicked: AddLeg = (side, patch) => update({ legs: [...draft.legs, { ...leg(nextLegId(draft, 'leg'), side), ...patch }] })
  const row = (each: LegDraft, index: number, lazy: boolean) => (
    <LegRow
      key={each.id}
      draft={each}
      title={`${lazy ? 'Lazy leg' : 'Leg'} ${index + 1}`}
      path={`/${lazy ? 'lazy_legs' : 'legs'}/${index}`}
      lazyIds={lazyIds}
      entry={entry}
      change={(patch) =>
        update({
          ...waitPatch(draft, patch),
          ...(lazy ? { lazyLegs: changedLegs(draft.lazyLegs, index, patch) } : { legs: changedLegs(draft.legs, index, patch) }),
        })
      }
      remove={() => update(withoutLeg(draft, each.id))}
    />
  )
  return (
    <Section title="Legs" prefix={['/legs', '/lazy_legs']} issues={issues}>
      <div className={hasChain && chainShown ? styles.beside : styles.form}>
        <div className={styles.form}>
          {draft.legs.map((each, index) => row(each, index, false))}
          <div className={styles.row}>
            <button type="button" onClick={() => update({ legs: [...draft.legs, leg(nextLegId(draft, 'leg'), 'CE')] })}>
              Add a leg
            </button>
            <button type="button" onClick={() => update({ lazyLegs: [...draft.lazyLegs, leg(nextLegId(draft, 'lazy'), 'CE')] })}>
              Add a lazy leg
            </button>
            {hasChain && (
              <button type="button" onClick={() => setChainShown(!chainShown)}>
                {chainShown ? 'Hide the option chain' : 'Show the option chain'}
              </button>
            )}
          </div>
          {draft.lazyLegs.length > 0 && <p className={styles.note}>Lazy legs wait for a leg's stop-loss or target to open them.</p>}
          {draft.lazyLegs.map((each, index) => row(each, index, true))}
        </div>
        {hasChain && chainShown && (
          <OptionChainPanel
            key={draft.underlying}
            underlying={draft.underlying}
            selection={draft.selectionPrice}
            firstSecond={firstSecond(draft)}
            onLeg={addPicked}
          />
        )}
      </div>
    </Section>
  )
}
