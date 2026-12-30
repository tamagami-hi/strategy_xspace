import type { NeededLevel, TableAnswer, WorthRow } from '../../api/types/whatifTable'
import styles from '../../styles/whatIfTable.module.css'
import { reasonWords } from '../reasonWords'
import type { Card } from './cards'
import { NOT_JUDGED, NOT_TOLD, cellText, columnName, exactText, isALot, levelText, neededText, pointsText, roomOf, signedText, toneOf, whenText } from './tableWords'

type Rows = readonly WorthRow[]

function isJudged(rows: Rows) {
  return rows.some((row) => !row.is_settlement && row.needs.some(({ missing }) => missing !== NOT_JUDGED))
}

function isBack({ row, paise, at, answer: { nearest, wanted_paise: wanted } }: { row: WorthRow; paise: number | null; at: number; answer: TableAnswer }) {
  const way = at < nearest ? 'below' : 'above'
  const isTold = row.needs.some((each) => (at === nearest || each.way === way) && each.paise !== null)
  return isTold && paise !== null && wanted !== null && paise >= wanted
}

function whyNotTold(rows: Rows, isTold: boolean) {
  const ofLevels = (needs: readonly NeededLevel[]) => needs.filter((each) => neededText(each) === NOT_TOLD).map(({ missing }) => missing)
  const missing = rows.flatMap((row) => [...row.missing, ...(isTold ? ofLevels(row.needs) : [])])
  return [...new Set(missing)].flatMap((reason) => (reason === null ? [] : [reasonWords(reason)]))
}

function Needed({ rows, wanted, roomFor }: { rows: Rows; wanted: number | null; roomFor: (row: WorthRow) => string | undefined }) {
  return (
    <tfoot>
      <tr className={styles.needs}>
        <th scope="row">
          {pointsText(wanted)}
          <small>needs</small>
        </th>
        {rows.map((row) => (
          <td key={`${row.ts} ${row.times ?? ''}`} data-room={roomFor(row)}>
            {row.needs.map((each) => (
              <span key={each.way} title={each.missing === null ? undefined : reasonWords(each.missing)}>
                {neededText(each)}
              </span>
            ))}
          </td>
        ))}
      </tr>
    </tfoot>
  )
}

export function WorthGrid({ answer, rows, card, underlying, onPress }: { answer: TableAnswer; rows: Rows; card: Card; underlying: string; onPress: (pressed: Card['pressed']) => void }) {
  const { now, levels_paise: levels, nearest, days_left: daysLeft, wanted_paise: wanted, lot_units: units } = answer
  const isTold = isJudged(rows)
  const chosen = Math.min(card.pressed[0], rows.length - 1)
  const roomFor = (row: WorthRow) => roomOf(row, card.show)
  const hasBack = isTold && rows.some((row) => row.paise.some((paise, at) => isBack({ row, paise, at, answer })))
  const fromTheTop = levels.map((level, at) => ({ level, at })).reverse()
  return (
    <div className={styles.result}>
      <table className={styles.grid} aria-label="What it is worth, by level and time" data-long={isALot(card.show)}>
        <thead>
          <tr>
            <th scope="col">
              {underlying}
              <small>from now</small>
            </th>
            {rows.map((row) => {
              const [name, small] = columnName(row, daysLeft)
              return (
                <th key={`${row.ts} ${row.times ?? ''}`} scope="col" data-room={roomFor(row)}>
                  {name}
                  <small>{small}</small>
                </th>
              )
            })}
          </tr>
        </thead>
        <tbody>
          {fromTheTop.map(({ level, at }) => (
            <tr key={level} data-near={at === nearest}>
              <th scope="row">
                {levelText(level)}
                <small>{signedText(level - now.index_paise, levelText)}</small>
              </th>
              {rows.map((row, place) => {
                const paise = row.paise[at] ?? null
                const text = cellText(card.show, { paise, worth: now.worth_paise, units })
                const from = at - nearest
                return (
                  <td key={`${row.ts} ${row.times ?? ''}`} data-room={roomFor(row)}>
                    <button
                      type="button"
                      aria-pressed={place === chosen && from === card.pressed[1]}
                      aria-label={`${underlying} at ${levelText(level)} ${whenText(row)}: ${text === NOT_TOLD ? 'not known' : text}`}
                      title={paise === null ? reasonWords(row.missing[at] ?? undefined) : exactText(paise)}
                      data-tone={isBack({ row, paise, at, answer }) ? 'back' : toneOf(paise, now.worth_paise)}
                      onClick={() => onPress([place, from])}
                    >
                      {text}
                    </button>
                  </td>
                )
              })}
            </tr>
          ))}
        </tbody>
        {isTold && <Needed rows={rows} wanted={wanted} roomFor={roomFor} />}
      </table>
      <p className={styles.key}>
        <span data-tone="less">less than now</span>
        <span data-tone="more">more than now</span>
        {hasBack && <span data-tone="back">your price is back</span>}
        {whyNotTold(rows, isTold).map((why) => (
          <span key={why}>{`${NOT_TOLD} ${why}`}</span>
        ))}
      </p>
    </div>
  )
}
