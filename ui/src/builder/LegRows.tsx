import { useState } from 'react'
import { useUnderlyings } from '../api/queries/strategies'
import type { Problem } from '../api/types'
import { type AddLeg, OptionChainPanel } from '../chain/OptionChainPanel'
import styles from '../styles/builder.module.css'
import { type Draft, type LegDraft, boundName, leg, nextLegId, withoutLeg } from './draft'
import { SectionFor } from './fields'
import { LegRow } from './LegRow'
import { ALONE_WHY } from './OneAtATimeFields'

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
      momentumAsked={draft.entryKind === 'momentum'}
      alone={draft.oneAtATime}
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
    <SectionFor of="legs" issues={issues}>
      <div className={hasChain && chainShown ? styles.beside : styles.form}>
        <div className={styles.form}>
          {draft.legs.map((each, index) => row(each, index, false))}
          <div className={styles.row}>
            <button type="button" onClick={() => update({ legs: [...draft.legs, leg(nextLegId(draft, 'leg'), 'CE')] })}>
              Add a leg
            </button>
            <button
              type="button"
              disabled={draft.oneAtATime}
              onClick={() => update({ lazyLegs: [...draft.lazyLegs, leg(nextLegId(draft, 'lazy'), 'CE')] })}
            >
              Add a lazy leg
            </button>
            {hasChain && (
              <button type="button" onClick={() => setChainShown(!chainShown)}>
                {chainShown ? 'Hide the option chain' : 'Show the option chain'}
              </button>
            )}
          </div>
          {draft.oneAtATime && <p className={styles.note}>{ALONE_WHY}</p>}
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
    </SectionFor>
  )
}
