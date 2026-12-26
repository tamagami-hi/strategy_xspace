import { useState } from 'react'
import type { GreeksAt, ReadingAnswer, WhatIfSetting } from '../api/types/whatif'
import { formatRupees } from '../format/rupees'
import { istTime } from '../format/time'
import { known } from '../format/unknown'
import styles from '../styles/whatIfTime.module.css'
import { type Measure, linesNotShown, linesThere, measuresOf } from './greekMeasures'
import { reasonWords, whyMissing } from './reasonWords'

type Greeks = NonNullable<ReadingAnswer['greeks']>

function Units({ lot, isLot, onLot }: { lot: number; isLot: boolean; onLot: (isLot: boolean) => void }) {
  return (
    <div role="group" aria-label="Counted for" className={styles.units}>
      <button type="button" aria-pressed={!isLot} onClick={() => onLot(false)}>
        One unit
      </button>
      <button type="button" aria-pressed={isLot} onClick={() => onLot(true)}>
        A lot of {lot}
      </button>
    </div>
  )
}

function Rows({ name, says, cells }: { name: string; says: string; cells: readonly { key: string; text: string }[] }) {
  return (
    <tbody>
      <tr>
        <th scope="rowgroup" colSpan={cells.length}>
          {name} <small>{says}</small>
        </th>
      </tr>
      <tr>
        {cells.map(({ key, text }) => (
          <td key={key}>{text}</td>
        ))}
      </tr>
    </tbody>
  )
}

function notesOf({ picture, lines, missing }: Greeks, isPointed: boolean, isTimeTrusted: boolean) {
  const smileReason = picture?.missing.with_the_smile
  return [
    ...(isPointed ? linesNotShown(lines, missing) : []),
    ...(isTimeTrusted ? [] : ['Theta is not shown, as what time takes is not.']),
    ...(smileReason === undefined ? [] : [`With the smile moving along, the two steps are not shown: ${reasonWords(smileReason)}.`]),
  ]
}

function Table({ greeks, reading, isPointed, setting, units }: { greeks: Greeks; reading: ReadingAnswer; isPointed: boolean; setting: WhatIfSetting; units: number }) {
  const { time } = reading
  const isTimeTrusted = time?.trusted === true
  const there = isPointed ? linesThere(greeks.lines) : []
  const columns: { key: string; name: string; greeks: GreeksAt | null }[] = [
    { key: 'now', name: 'Now', greeks: greeks.picture },
    ...there.map(({ line, name, greeks: at }) => ({ key: line, name, greeks: at })),
  ]
  const cell = ({ read, write }: Measure, at: GreeksAt | null) => known(at === null ? null : read(at), (value) => write(value * units))
  const measures = measuresOf(setting, isTimeTrusted, greeks.picture?.missing.with_the_smile === undefined)
  return (
    <>
      <div className={styles.scroll}>
        <table className={styles.figures}>
          <thead>
            <tr>
              {columns.map(({ key, name }) => (
                <th key={key} scope="col">
                  {name}
                </th>
              ))}
            </tr>
          </thead>
          {measures.map((measure) => (
            <Rows
              key={measure.name}
              name={measure.name}
              says={measure.says}
              cells={columns.map(({ key, greeks: at }) => ({ key, text: cell(measure, at) }))}
            />
          ))}
          {isTimeTrusted && there.length > 0 && (
            <Rows
              name="Taken by time"
              says={`Along each line since ${istTime(time.ts)}`}
              cells={[
                { key: 'now', text: '' },
                ...there.map(({ line }) => ({ key: line, text: known(time.part_so_far[line], (paise) => formatRupees(paise * units)) })),
              ]}
            />
          )}
        </table>
      </div>
      {notesOf(greeks, isPointed, isTimeTrusted).map((note) => (
        <p key={note} className={styles.small}>
          {note}
        </p>
      ))}
    </>
  )
}

export function GreeksTable({ reading, isPointed, setting }: { reading: ReadingAnswer; isPointed: boolean; setting: WhatIfSetting }) {
  const [isLot, setLot] = useState(false)
  const { greeks, lot_units: lot, missing, time, ts } = reading
  const now = istTime(time?.ts ?? setting.minute_ts)
  return (
    <section aria-label="The Greeks" className={styles.block}>
      <div className={styles.head}>
        <h3>The Greeks</h3>
        {greeks !== null && lot !== null && <Units lot={lot} isLot={isLot} onLot={setLot} />}
      </div>
      {greeks === null ? (
        <p className={styles.held}>The Greeks are not known: {whyMissing(missing, 'greeks')}.</p>
      ) : (
        <>
          <p className={styles.small}>
            {isPointed
              ? `Now is ${now}. The lines are read at ${istTime(ts)}, the minute last pointed at.`
              : `Now is ${now}. Point at a minute in a chart to read the lines there.`}
          </p>
          {lot === null && <p className={styles.small}>The lot size is unknown, so nothing is counted for a lot.</p>}
          <Table greeks={greeks} reading={reading} isPointed={isPointed} setting={setting} units={isLot && lot !== null ? lot : 1} />
        </>
      )}
    </section>
  )
}
