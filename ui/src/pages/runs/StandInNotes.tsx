import { useVersion } from '../../api/queries/runs'
import { type StandInsAsked, type StandInsMode, useStandIns } from '../../api/queries/standIns'
import type { Range } from '../../api/queries/strategies'
import { FailedRead } from '../../components/FailedRead'
import { StandIns } from '../../components/StandIns'
import styles from '../../styles/standIns.module.css'
import type { DataChoice } from './dataChoice'
import { rangeProblem } from './setup'

export function standInsMode(data: DataChoice | null, hybrid: boolean): StandInsMode | null {
  if (data === null) {
    return null
  }
  if (hybrid || data === 'both') {
    return 'hybrid'
  }
  return data === 'minutes' ? 'ohlc' : 'per_second'
}

export function StandInNotes({ range, ...asked }: Omit<StandInsAsked, 'range'> & { range: Range | null }) {
  const saved = useVersion(asked.strategy, asked.version)
  const own = saved.data?.own_rows_from ?? null
  const isOlder = own !== null && range !== null && rangeProblem(range) === null && range.from < own
  const found = useStandIns({ ...asked, range: isOlder ? range : null })
  return (
    <>
      <FailedRead what="The lot sizes and charges that would stand in" error={saved.error ?? found.error} />
      {isOlder && found.isLoading && <p className={styles.reading}>Reading which lot sizes and charges stand in…</p>}
      <StandIns notes={(isOlder && found.data?.notes) || []} />
    </>
  )
}
