import type { UseInfiniteQueryResult } from '@tanstack/react-query'
import { type Pages, rowsOf } from '../../api/queries/admin'
import type { CoveredDay, LotDayFile } from '../../api/types/lotDays'
import { countText, counted } from '../../format/counts'
import styles from '../../styles/admin.module.css'
import { SOURCES } from './LotDayTable'
import { More } from './More'
import { Panel } from './Panel'
import { WideTable } from './WideTable'

export function fileText(file: LotDayFile | null, marketDay: boolean) {
  if (file === null) {
    return marketDay ? 'not read' : ''
  }
  return file.error === null ? counted(file.lots, 'lots') : `refused: ${file.error}`
}

function FileCell({ file, marketDay }: { file: LotDayFile | null; marketDay: boolean }) {
  const refused = file !== null && file.error !== null
  return <td className={refused ? styles.problem : undefined}>{fileText(file, marketDay)}</td>
}

export function LotCoverage({
  pages,
  chosen,
  onChoose,
}: {
  pages: UseInfiniteQueryResult<Pages<CoveredDay>>
  chosen: string | null
  onChoose: (day: string) => void
}) {
  const days = rowsOf(pages.data)
  return (
    <>
      <Panel title="Coverage by source" count={counted(days.length, 'days')}>
        {days.length === 0 && <p>No NSE or Dhan file is read yet</p>}
        {days.length > 0 && (
          <WideTable label="Coverage by source">
            <thead>
              <tr>
                <th>Day</th>
                <th>NSE</th>
                <th>Dhan</th>
                <th>Stands</th>
                <th className={styles.figure}>Disagreements</th>
              </tr>
            </thead>
            <tbody>
              {days.map((day) => (
                <tr key={day.date} aria-current={day.date === chosen ? 'date' : undefined}>
                  <td>
                    <button type="button" onClick={() => onChoose(day.date)}>
                      {day.date}
                    </button>
                    {day.market_day ? '' : ' no session'}
                  </td>
                  <FileCell file={day.nse} marketDay={day.market_day} />
                  <FileCell file={day.dhan} marketDay={day.market_day} />
                  <td>{day.stands === null ? '' : SOURCES[day.stands]}</td>
                  <td className={styles.figure}>{day.disagreements === 0 ? '' : countText(day.disagreements)}</td>
                </tr>
              ))}
            </tbody>
          </WideTable>
        )}
      </Panel>
      <More pages={pages} noun="days" />
    </>
  )
}
