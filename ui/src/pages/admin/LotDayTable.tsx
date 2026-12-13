import type { UseInfiniteQueryResult } from '@tanstack/react-query'
import { type Pages, rowsOf } from '../../api/queries/admin'
import type { DayLot } from '../../api/types/lotDays'
import { type Column, VirtualTable } from '../../components/VirtualTable'
import { ReadFailure } from '../../components/ReadFailure'
import { countText } from '../../format/counts'
import styles from '../../styles/admin.module.css'
import { useKept } from '../shell/kept'
import { More } from './More'
import { Panel } from './Panel'

const KINDS: Record<string, string> = {
  index_option: 'Index option',
  index_future: 'Index future',
  stock_future: 'Stock future',
  stock_option: 'Stock option',
  equity: 'Cash',
}

export const SOURCES = { nse: 'NSE', dhan: 'Dhan' } as const

function lotText(lot: number | null) {
  return lot === null ? '' : countText(lot)
}

function nseText(row: DayLot, day: string) {
  const lot = lotText(row.nse_lot)
  return row.nse_date === null || row.nse_date === day ? lot : `${lot} from ${row.nse_date}`
}

export function sourceText(row: DayLot) {
  if (row.nse_lot !== null && row.dhan_lot !== null) {
    return row.disagrees ? 'Dhan, NSE differs' : 'Dhan and NSE'
  }
  return row.source === null ? '' : SOURCES[row.source]
}

function disagreement(row: DayLot) {
  if (!row.disagrees) {
    return ''
  }
  return (
    <span className={styles.problem}>
      NSE {lotText(row.nse_lot)}, Dhan {lotText(row.dhan_lot)}: Dhan's stands
    </span>
  )
}

const columns = (day: string): Column<DayLot>[] => [
  { key: 'underlying', header: 'Underlying', rem: 8, cell: (row) => row.underlying },
  { key: 'kind', header: 'Kind', rem: 7.5, cell: (row) => KINDS[row.instrument_kind] ?? row.instrument_kind },
  { key: 'expiry', header: 'Expiry', rem: 7, cell: (row) => row.expiry_date ?? 'none' },
  { key: 'lot', header: 'Lot', rem: 5.5, cell: (row) => lotText(row.lot_size) },
  { key: 'source', header: 'Source', rem: 7.5, cell: sourceText },
  { key: 'nse', header: 'NSE', rem: 7, cell: (row) => nseText(row, day) },
  { key: 'dhan', header: 'Dhan', rem: 5.5, cell: (row) => lotText(row.dhan_lot) },
  { key: 'disagreement', header: 'Disagreement', rem: 10, text: 'wrap', cell: disagreement },
]

function rowKey(row: DayLot) {
  return `${row.underlying}|${row.instrument_kind}|${row.expiry_date ?? ''}`
}

const ABOUT =
  "Dhan's file, downloaded at 09:00 each market day, gives the lot of every contract it lists, NSE's and BSE's, and each stock's cash lot. NSE's file is matched against it: where the two differ, Dhan's stands. On a day with no Dhan file, or for a contract Dhan does not list, NSE's lot stands where its MinLot and NewBrdLotQty agree."

export function LotDayTable({
  day,
  pages,
  chosen,
  onChoose,
}: {
  day: string
  pages: UseInfiniteQueryResult<Pages<DayLot>>
  chosen: string
  onChoose: (day: string) => void
}) {
  const [disagreeing, setDisagreeing] = useKept('admin:lot-days:disagreeing', false)
  const title = `Lots on ${day}`
  return (
    <>
      <Panel title={title}>
        <div className={styles.tools}>
          <label>
            Day
            <input type="date" value={day} onChange={(event) => onChoose(event.target.value)} />
          </label>
          {chosen !== '' && (
            <button type="button" onClick={() => onChoose('')}>
              Latest day
            </button>
          )}
          <label>
            <input
              type="checkbox"
              checked={disagreeing}
              onChange={(event) => setDisagreeing(event.target.checked)}
            />
            Only disagreements
          </label>
        </div>
        <p className={styles.note}>{ABOUT}</p>
        <ReadFailure what={`The lots of ${day}`} query={pages} />
        {!pages.isError && pages.isPlaceholderData && <p role="status">Reading the lots of {day}</p>}
        {!pages.isError && !pages.isPlaceholderData && pages.data && (
          <VirtualTable
            label={title}
            columns={columns(day)}
            rows={rowsOf(pages.data)}
            rowKey={rowKey}
            empty={disagreeing ? 'NSE and Dhan agree on every lot of this day' : 'No lot is read for this day'}
          />
        )}
      </Panel>
      {!pages.isError && !pages.isPlaceholderData && <More pages={pages} noun="lots" />}
    </>
  )
}
