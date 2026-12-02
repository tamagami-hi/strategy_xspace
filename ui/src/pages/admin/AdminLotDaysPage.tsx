import type { UseInfiniteQueryResult } from '@tanstack/react-query'
import { type Pages, rowsOf, useMarket } from '../../api/queries/admin'
import { useCoverage, useDayLots, useDownloads } from '../../api/queries/lotDays'
import type { MarketOverview } from '../../api/types/admin'
import type { CoveredDay, DayLot, LotDownload } from '../../api/types/lotDays'
import { ReadFailure } from '../../components/ReadFailure'
import styles from '../../styles/admin.module.css'
import { useKept } from '../shell/kept'
import { LotCoverage } from './LotCoverage'
import { LotDayTable } from './LotDayTable'
import { LotDownloads } from './LotDownloads'
import { problemsOf } from './Problems'

interface Read {
  coverage: UseInfiniteQueryResult<Pages<CoveredDay>>
  downloads: UseInfiniteQueryResult<Pages<LotDownload>>
  market: MarketOverview
  chosen: string
  choose: (day: string) => void
}

export function latestDay(days: CoveredDay[]) {
  const read = days.filter((day) => day.nse !== null || day.dhan !== null)
  return read.at(-1)?.date ?? null
}

function Body({ read, day, lots }: { read: Read; day: string | null; lots: UseInfiniteQueryResult<Pages<DayLot>> | null }) {
  return (
    <>
      {lots === null && <p>No day's lots are read yet</p>}
      {lots !== null && day !== null && (
        <LotDayTable day={day} pages={lots} chosen={read.chosen} onChoose={read.choose} />
      )}
      <LotCoverage pages={read.coverage} chosen={day} onChoose={read.choose} />
      <LotDownloads pages={read.downloads} refresh={read.market.lot_refresh} />
    </>
  )
}

function WithDay({ read, day }: { read: Read; day: string }) {
  const [disagreeing] = useKept('admin:lot-days:disagreeing', false)
  const lots = useDayLots(day, disagreeing)
  return (
    <>
      <ReadFailure what={`The lots of ${day}`} query={lots} alone={problemsOf} />
      {lots.data && <Body read={read} day={day} lots={lots} />}
    </>
  )
}

export function AdminLotDaysPage() {
  const coverage = useCoverage()
  const downloads = useDownloads()
  const market = useMarket()
  const [chosen, choose] = useKept('admin:lot-days:day', '')
  const days = rowsOf(coverage.data)
  const day = chosen === '' ? latestDay(days) : chosen
  const ready = coverage.data && downloads.data && market.data
  const read = market.data && { coverage, downloads, market: market.data, chosen, choose }
  return (
    <section className={styles.page} aria-label="Lots by day">
      <ReadFailure what="The coverage of lot days" query={coverage} alone={problemsOf} />
      <ReadFailure what="The downloads" query={downloads} alone={problemsOf} />
      <ReadFailure what="The market data" query={market} alone={problemsOf} />
      {ready && read && day === null && <Body read={read} day={null} lots={null} />}
      {ready && read && day !== null && <WithDay read={read} day={day} />}
    </section>
  )
}
