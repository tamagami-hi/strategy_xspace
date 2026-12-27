import type { ReactNode } from 'react'
import type { WhatIfOffer, WhatIfSetting } from '../../api/types/whatif'
import basis from '../../styles/whatIfBasis.module.css'
import styles from '../../styles/whatIfTime.module.css'
import { EventBlocks } from '../events/EventBlocks'
import type { WhatIfPartProps } from '../part'
import { trustText } from '../turnWords'
import { NO_RULE } from '../words'
import {
  RANGE,
  type Verdict,
  alikeText,
  bendsText,
  eventsText,
  fewText,
  groupRows,
  groupWarning,
  haltsText,
  noGroupsText,
  notBuilt,
  numberRows,
  recordText,
  restsText,
  ruleText,
  runRows,
  spreadsText,
  testedRows,
  yearsText,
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

function Cells({ row: [name, ...cells] }: { row: readonly string[] }) {
  return (
    <tr>
      <th scope="row">{name}</th>
      {cells.map((cell, at) => (
        <td key={at}>{cell}</td>
      ))}
    </tr>
  )
}

function PastDays({ setting }: { setting: WhatIfSetting }) {
  const runs = runRows(setting)
  return (
    <Block title="The past days">
      <p>{alikeText(setting)}</p>
      <Held words={fewText(setting)} />
      {runs.length > 0 && (
        <Table heads={['Of the paths', 'Past days drawn from']}>
          {runs.map((row) => (
            <Cells key={row[0]} row={row} />
          ))}
        </Table>
      )}
    </Block>
  )
}

function Numbers({ setting }: { setting: WhatIfSetting }) {
  const numbers = numberRows(setting)
  if (numbers.length === 0) {
    return <Held words="Its numbers for this start are unknown: the answer gives no reason." />
  }
  return (
    <>
      <p>{restsText(setting)}</p>
      <Table heads={['Number', 'Value', 'Range']}>
        {numbers.map((row) => (
          <Cells key={row[0]} row={row} />
        ))}
      </Table>
      <p className={styles.small}>{RANGE}</p>
    </>
  )
}

function Rule({ offer: { rule }, setting }: { offer: WhatIfOffer; setting: WhatIfSetting }) {
  return (
    <Block title="The rule">
      {rule === null ? (
        <Held words={NO_RULE} />
      ) : (
        <>
          <p>{ruleText(rule)}</p>
          <p>{yearsText(rule)}</p>
          <p>{bendsText(rule)}</p>
          <Numbers setting={setting} />
        </>
      )}
    </Block>
  )
}

function Tested({ offer }: { offer: WhatIfOffer }) {
  const spreads = spreadsText(offer)
  const record = recordText(offer)
  const rows = testedRows(offer)
  if (rows.length === 0 && record === null && spreads === null) {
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
      {spreads !== null && <p>{spreads}</p>}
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

export function BasisPart({ session, offer, setting, picture }: WhatIfPartProps) {
  const absent = notBuilt(offer, picture)
  const isHaltExplained = picture?.explained?.some(({ kind }) => kind === 'halt') ?? false
  return (
    <div className={styles.part}>
      <EventBlocks session={session} offer={offer} setting={setting} picture={picture} />
      <Held words={eventsText(offer, setting)} />
      <Held words={trustText(offer)} />
      <PastDays setting={setting} />
      <Rule offer={offer} setting={setting} />
      <Tested offer={offer} />
      <VixGroups offer={offer} setting={setting} />
      {picture !== null && !isHaltExplained && (
        <Block title="Trading halts">
          <p>{haltsText(picture)}</p>
        </Block>
      )}
      {absent.length > 0 && (
        <Block title="Not in the picture yet">
          <ul className={basis.absent}>
            {absent.map((name) => (
              <li key={name}>{name}</li>
            ))}
          </ul>
        </Block>
      )}
    </div>
  )
}
