import type { ReactNode } from 'react'
import type { WhatIfOffer, WhatIfSetting } from '../../api/types/whatif'
import basis from '../../styles/whatIfBasis.module.css'
import styles from '../../styles/whatIfTime.module.css'
import { fewMinutesText, openingOf } from '../early'
import { EventBlocks } from '../events/EventBlocks'
import type { WhatIfPartProps } from '../part'
import { whyClosestEnd } from '../charts/closest'
import { notesOf } from '../charts/picture'
import { notesOn, otherNotes } from '../laidNotes'
import { bandText, bandWarning } from '../straddleBand'
import { trustText } from '../turnWords'
import {
  type Verdict,
  alikeText,
  differentText,
  eveningText,
  eventsText,
  fewText,
  groupRows,
  groupWarning,
  haltsText,
  noGroupsText,
  recordText,
  spreadsText,
  testedRows,
} from './basisWords'

const VERDICT_LOOKS: Record<Verdict, string> = { Passed: 'passed', 'Not passed': 'failed' }

function Block({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section aria-label={title} className={styles.block}>
      <h3>{title}</h3>
      {children}
    </section>
  )
}

function Held({ words }: { words: string | null }) {
  return words === null ? null : <p className={styles.held}>{words}</p>
}

function Judged({ verdict }: { verdict: Verdict }) {
  return (
    <td>
      <span className={basis.verdict} data-verdict={VERDICT_LOOKS[verdict]}>
        {verdict}
      </span>
    </td>
  )
}

function Table({ heads, children }: { heads: readonly string[]; children: ReactNode }) {
  return (
    <table className={basis.table}>
      <thead>
        <tr>
          {heads.map((head) => (
            <th key={head} scope="col">
              {head}
            </th>
          ))}
        </tr>
      </thead>
      <tbody>{children}</tbody>
    </table>
  )
}

function PastDays({ session, setting, picture }: Pick<WhatIfPartProps, 'session' | 'setting' | 'picture'>) {
  const opens = openingOf(session)
  return (
    <Block title="The past days">
      <p>{alikeText(setting, opens)}</p>
      <Held words={fewText(setting)} />
      <Held words={differentText(setting)} />
      <Held words={eveningText(setting)} />
      <Held words={fewMinutesText(picture?.minute_ts ?? setting.minute_ts, opens)} />
    </Block>
  )
}

function Tested({ offer, setting }: { offer: WhatIfOffer; setting: WhatIfSetting }) {
  const spreads = spreadsText(offer)
  const record = recordText(offer)
  const band = bandText(offer, setting)
  const rows = testedRows(offer)
  if (rows.length === 0 && record === null && band === null && spreads === null) {
    return null
  }
  return (
    <Block title="What has been tested">
      {rows.length > 0 && (
        <Table heads={['Test', 'Outcome']}>
          {rows.map(([name, verdict]) => (
            <tr key={name}>
              <th scope="row">{name}</th>
              <Judged verdict={verdict} />
            </tr>
          ))}
        </Table>
      )}
      {record !== null && <p>{record}</p>}
      {band !== null && <p>{band}</p>}
      {spreads !== null && <p>{spreads}</p>}
    </Block>
  )
}

function ChartNotes({ charts, picture, offer, setting }: Pick<WhatIfPartProps, 'charts' | 'picture' | 'offer' | 'setting'>) {
  return charts.map(({ name, source }) => {
    const notes = [...notesOf(picture, source), ...whyClosestEnd(source, setting), ...notesOn(source, offer, setting)]
    return notes.length === 0 ? null : (
      <Block key={name} title={name}>
        {notes.map((words) => (
          <p key={words}>{words}</p>
        ))}
      </Block>
    )
  })
}

function Laid({ charts, offer, setting }: Pick<WhatIfPartProps, 'charts' | 'offer' | 'setting'>) {
  const laid = otherNotes(
    offer,
    setting,
    charts.map(({ source }) => source),
  )
  return laid.length === 0 ? null : (
    <Block title="Notes laid on this server">
      {laid.map((words) => (
        <p key={words}>{words}</p>
      ))}
    </Block>
  )
}

function VixGroups({ offer, setting }: { offer: WhatIfOffer; setting: WhatIfSetting }) {
  const groups = groupRows(offer, setting)
  const none = offer.vix_groups.length === 0 ? noGroupsText(offer) : null
  const warning = groupWarning(setting.vix_group)
  if (groups.length === 0 && none === null && warning === null) {
    return null
  }
  return (
    <Block title="India VIX">
      <Held words={warning} />
      {none !== null && <p>{none}</p>}
      {groups.length > 0 && (
        <Table heads={['Days that began', 'India VIX', 'Outcome']}>
          {groups.map(([name, bounds, verdict]) => (
            <tr key={name}>
              <th scope="row">{name}</th>
              <td>{bounds}</td>
              <Judged verdict={verdict} />
            </tr>
          ))}
        </Table>
      )}
    </Block>
  )
}

export function BasisPart({ session, offer, setting, picture, charts }: WhatIfPartProps) {
  const isHaltExplained = picture?.explained?.some(({ kind }) => kind === 'halt') ?? false
  return (
    <div className={styles.part}>
      <Held words={bandWarning(offer, setting)?.whole ?? null} />
      <EventBlocks session={session} offer={offer} setting={setting} picture={picture} />
      <Held words={eventsText(offer, setting)} />
      <Held words={trustText(offer)} />
      <ChartNotes {...{ charts, picture, offer, setting }} />
      <PastDays {...{ session, setting, picture }} />
      <Tested offer={offer} setting={setting} />
      <Laid {...{ charts, offer, setting }} />
      <VixGroups offer={offer} setting={setting} />
      {picture !== null && !isHaltExplained && (
        <Block title="Trading halts">
          <p>{haltsText(picture)}</p>
        </Block>
      )}
    </div>
  )
}
