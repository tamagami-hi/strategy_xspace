import type { ReactNode } from 'react'
import type { ReadingAnswer } from '../../api/types/whatif'
import { ReadFailure } from '../../components/ReadFailure'
import styles from '../../styles/whatIfWhy.module.css'
import { ContractChoice } from '../ContractChoice'
import { LineChoice } from '../LineChoice'
import { ReadAt } from '../ReadAt'
import { trustNote } from '../charts/picture'
import type { WhatIfPartProps } from '../part'
import { pricesTrustText } from '../pricesTrust'
import { formatRupees } from '../../format/rupees'
import { whyMissing } from '../reasonWords'
import { trustOf } from '../trust'
import { useContract } from '../useContract'
import { useInView } from '../useInView'
import { minuteOn, useLine } from '../useLine'
import { usePointed } from '../usePointed'
import { useReading } from '../useReading'
import { MoveTable } from './MoveTable'
import { PricedIn } from './PricedIn'
import { SmileChart } from './SmileChart'
import { WhyMoved } from './WhyMoved'

function Block({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section aria-label={title} className={`${styles.block} ${styles.section}`}>
      <h3>{title}</h3>
      {children}
    </section>
  )
}

function Moved({ reading }: { reading: ReadingAnswer }) {
  const { why, line, ts, missing } = reading
  return why === null ? (
    <p className={styles.held}>Why the price moved is not known: {whyMissing(missing, 'why')}.</p>
  ) : (
    <WhyMoved why={why} line={line} ts={ts} missing={missing} />
  )
}

function AtBothEnds({ reading: { range, missing } }: { reading: ReadingAnswer }) {
  const [one, other] = range?.by_the_rule_s_range_paise ?? [null, null]
  if (one !== null && other !== null) {
    return <p className={styles.small}>{`With the rule's numbers at either end of their range this price would be ${formatRupees(one)} or ${formatRupees(other)}.`}</p>
  }
  return missing.range === 'it_traded' ? null : (
    <p className={styles.small}>{`What this price would be at either end of the rule's range is not known: ${whyMissing(missing, 'range')}.`}</p>
  )
}

function Moves({ reading: { table, ts, missing } }: { reading: ReadingAnswer }) {
  return table === null ? (
    <p className={styles.held}>These prices are not known: {whyMissing(missing, 'table')}.</p>
  ) : (
    <MoveTable table={table} ts={ts} missing={missing} />
  )
}

export function WhyPart({ session, offer, setting, picture, shown }: WhatIfPartProps) {
  const { contract, offered: contracts, choose: chooseContract } = useContract(setting, shown)
  const { line, offered, choose } = useLine(setting)
  const pointed = usePointed()
  const { isInView, watch } = useInView()
  const minute = picture && minuteOn(line, pointed, picture, setting)
  const query = useReading(picture && minute && { replay: session.id, version: picture.version, line, ts: minute.ts, contract }, isInView)
  const reading = query.data
  const [mark = null] = trustNote(trustOf(offer.marks, { kind: 'ce' }))
  return (
    <div ref={watch} className={styles.part}>
      <ContractChoice contract={contract} offered={contracts} underlying={session.underlying} atm={setting.strikes.at_the_money_paise} onContract={chooseContract} />
      <LineChoice line={line} offered={offered} onLine={choose} />
      {picture === null && <p className={styles.held}>Why a price moved is read with the first picture.</p>}
      {picture && minute && <ReadAt line={line} minute={minute} picture={picture} trust={pricesTrustText(offer)} />}
      <ReadFailure what="Why the price moved" query={query} />
      {reading && (
        <Block title="Why the price moved">
          <Moved reading={reading} />
          <AtBothEnds reading={reading} />
        </Block>
      )}
      {picture && (
        <Block title="Priced in against what came">
          <PricedIn replay={session.id} picture={picture} offered={offered} isInView={isInView} />
        </Block>
      )}
      {reading && (
        <>
          <Block title="The smile">
            <SmileChart reading={reading} atm={setting.strikes.at_the_money_paise} mark={mark} />
          </Block>
          <Block title="If the index and volatility move">
            <Moves reading={reading} />
          </Block>
        </>
      )}
    </div>
  )
}
