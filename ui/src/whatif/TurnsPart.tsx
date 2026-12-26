import type { MiddleOf90, WhatIfOffer, WhatIfSetting, WhatIfTurns } from '../api/types/whatif'
import { formatRupees } from '../format/rupees'
import { known } from '../format/unknown'
import styles from '../styles/whatIfTime.module.css'
import type { WhatIfPartProps } from './part'
import { whyMissing } from './reasonWords'
import {
  NOT_FORETOLD,
  TOO_FEW,
  type TurnRow,
  WAYS,
  areEnough,
  countOf,
  eitherText,
  endName,
  livelyText,
  meaningText,
  trustText,
  turnRows,
  whenText,
  whyNoPremiums,
} from './turnWords'
import { contractName } from './useContract'

type Way = (typeof WAYS)[number]

function Middle({ of }: { of: MiddleOf90 | null }) {
  if (of === null || of.middle_paise === null) {
    return <td>unknown</td>
  }
  const { middle_paise: middle, from_paise: from, to_paise: to } = of
  return (
    <td>
      <strong>{formatRupees(middle)}</strong> <small>{`${known(from, formatRupees)} to ${known(to, formatRupees)}`}</small>
    </td>
  )
}

function Premiums({ rows, turn, end, underlying }: { rows: readonly TurnRow[]; turn: string; end: string; underlying: string }) {
  const heads = ['Now', `At the ${turn}`, `At ${end}`]
  return (
    <>
      <div className={styles.scroll}>
        <table className={styles.figures}>
          <thead>
            <tr>
              {heads.map((head) => (
                <th key={head} scope="col">
                  {head}
                </th>
              ))}
            </tr>
          </thead>
          {rows.map(({ contract, now, there, end: last }) => (
            <tbody key={contract}>
              <tr>
                <th scope="rowgroup" colSpan={heads.length}>
                  {contractName(contract, underlying)}
                </th>
              </tr>
              <tr>
                <td>{known(now, formatRupees)}</td>
                <Middle of={there} />
                <Middle of={last} />
              </tr>
            </tbody>
          ))}
        </table>
      </div>
      <p className={styles.small}>Of these paths alone: the middle one, and where 90 of 100 lie.</p>
    </>
  )
}

function OneWay({ words, turns, rows, end, underlying }: { words: Way; turns: WhatIfTurns; rows: readonly TurnRow[]; end: string; underlying: string }) {
  const { way, name, many, one, turn } = words
  const paths = turns.on_the_paths[way]
  const past = turns.on_past_days[way]
  return (
    <section aria-label={name} className={styles.block}>
      <p className={styles.count}>
        <strong>{countOf(paths.count, paths.of)}</strong> paths {paths.count === 1 ? one : many}
      </p>
      <p className={styles.small}>{countOf(past.count, past.of)} past days did so from this hour.</p>
      {areEnough(paths) ? (
        <>
          <p>{whenText(paths, turn)}</p>
          {rows.length > 0 && <Premiums rows={rows} turn={turn} end={end} underlying={underlying} />}
        </>
      ) : (
        <p className={styles.small}>{TOO_FEW}</p>
      )}
    </section>
  )
}

function Turns({ turns, offer, setting, shown, underlying }: { turns: WhatIfTurns; offer: WhatIfOffer; setting: WhatIfSetting; shown: readonly string[]; underlying: string }) {
  const trust = trustText(offer)
  const withheld = whyNoPremiums(turns, offer)
  const premiums = withheld === null ? turns.premiums : null
  return (
    <>
      {trust !== null && <p className={styles.held}>{trust}</p>}
      {WAYS.map((words) => (
        <OneWay
          key={words.way}
          words={words}
          turns={turns}
          rows={premiums === null ? [] : turnRows(premiums, words.way, setting, shown)}
          end={endName(turns.until_ts, setting)}
          underlying={underlying}
        />
      ))}
      {withheld !== null && <p className={styles.held}>{withheld}</p>}
      <p>{eitherText(turns)}</p>
      <p>{livelyText(turns, setting)}</p>
      <p className={styles.small}>{meaningText(turns, setting)}</p>
    </>
  )
}

export function TurnsPart({ session, offer, setting, picture, shown }: WhatIfPartProps) {
  const turns = picture?.turns ?? null
  return (
    <div className={styles.part}>
      {picture === null && <p className={styles.held}>Paths that turn are counted with the first picture.</p>}
      {picture !== null && turns === null && <p className={styles.held}>No turn is counted from this minute: {whyMissing(picture.missing ?? {}, 'turns')}.</p>}
      {turns !== null && <Turns turns={turns} offer={offer} setting={setting} shown={shown} underlying={session.underlying} />}
      <p>{NOT_FORETOLD}</p>
    </div>
  )
}
