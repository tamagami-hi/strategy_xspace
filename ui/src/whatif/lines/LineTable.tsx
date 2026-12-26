import type { ReactNode } from 'react'
import type { LineTable as Drawn, PaiseAt, PathLineName } from '../../api/types/whatif'
import { strikeText } from '../../format/strike'
import { istTime } from '../../format/time'
import styles from '../../styles/whatIfLines.module.css'
import type { LineName } from '../charts/paint'
import { LineSample } from './LineSample'
import type { LineFigures } from './figures'
import { levelText, percentText, pointsText, premiumText } from './figureText'

export interface LineColumn {
  key: LineName
  name: string
  figures: LineFigures | null
  until: number | null
}

type Cell = readonly [text: string, under?: string]
type Figure = readonly [name: string, read: (figures: LineFigures, until: number | null) => Cell]

const SHORT: Record<PathLineName, string> = { lower: 'Lower', normal: 'Normal', upper: 'Upper', added: 'Added' }

function timed(text: string, ts: number | null): Cell {
  return ts === null ? [text] : [text, istTime(ts)]
}

function levelAt({ paise, ts }: PaiseAt) {
  return timed(levelText(paise), ts)
}

function changeOf({ start_paise: start, close_paise: close, change_percent: percent }: LineFigures): Cell {
  return start === null || close === null ? [percentText(percent)] : [percentText(percent), pointsText(close - start, start)]
}

function ofStraddle(read: (straddle: NonNullable<LineFigures['straddle']>, until: number | null) => Cell): Figure[1] {
  return ({ straddle }, until) => (straddle === null ? [premiumText(null)] : read(straddle, until))
}

const INDEX: readonly Figure[] = [
  ['Close', ({ close_paise: close }, until) => timed(levelText(close), until)],
  ['Change', changeOf],
  ['Lowest', ({ lowest }) => levelAt(lowest)],
  ['Highest', ({ highest }) => levelAt(highest)],
  ['Largest hour', ({ largest_within_an_hour_paise: largest, start_paise: start }) => [pointsText(largest, start)]],
]
const STRADDLE: readonly Figure[] = [
  ['Highest', ofStraddle(({ highest }) => timed(premiumText(highest.paise), highest.ts))],
  ['Lowest', ofStraddle(({ lowest }) => timed(premiumText(lowest.paise), lowest.ts))],
  ['Close', ofStraddle(({ close_paise: close }, until) => timed(premiumText(close), until))],
]

export function lineColumns(tables: readonly Drawn[]): LineColumn[] {
  return tables.map(({ line, ...figures }) => ({ key: line, name: SHORT[line], figures, until: null }))
}

function Rows({ figures, columns }: { figures: readonly Figure[]; columns: readonly LineColumn[] }) {
  return figures.map(([name, read]) => (
    <tr key={name}>
      <th scope="row">{name}</th>
      {columns.map((column) => {
        const [text, under] = column.figures === null ? [''] : read(column.figures, column.until)
        return (
          <td key={column.key}>
            {text}
            {under !== undefined && <small>{under}</small>}
          </td>
        )
      })}
    </tr>
  ))
}

export function LineTable({ columns, strike, children }: { columns: readonly LineColumn[]; strike: number | null; children: ReactNode }) {
  return (
    <div className={styles.figures}>
      <table className={styles.table} aria-label="The figures of the lines">
        <thead>
          <tr>
            <td />
            {columns.map(({ key, name }) => (
              <th key={key} scope="col">
                <LineSample name={key} />
                {name}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          <Rows figures={INDEX} columns={columns} />
        </tbody>
        <tbody>
          <tr>
            <th scope="rowgroup" colSpan={columns.length + 1} className={styles.group}>
              {strike === null ? 'Straddle at the money at the start, ₹' : `Straddle at ${strikeText(strike)}, at the money at the start, ₹`}
            </th>
          </tr>
          <Rows figures={STRADDLE} columns={columns} />
        </tbody>
      </table>
      {children}
    </div>
  )
}
