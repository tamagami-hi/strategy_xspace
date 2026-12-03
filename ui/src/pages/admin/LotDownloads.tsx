import type { UseInfiniteQueryResult } from '@tanstack/react-query'
import { type Pages, rowsOf } from '../../api/queries/admin'
import { lotDaysKey } from '../../api/queries/lotDays'
import type { LotRefresh } from '../../api/types/admin'
import type { LotDownload } from '../../api/types/lotDays'
import { type Column, VirtualTable } from '../../components/VirtualTable'
import { countText, counted } from '../../format/counts'
import { istDateTime } from '../../format/time'
import styles from '../../styles/admin.module.css'
import { AskLotRefresh, type Wording } from './AskLotRefresh'
import { More } from './More'
import { Panel } from './Panel'

const DOWNLOAD: Wording = {
  button: "Download Dhan's file now",
  question: "Download Dhan's instrument master now, keep it, and record today's lots from it.",
}

const COUNTS = [
  ['added', 'added'],
  ['corrected', 'corrected'],
  ['unchanged', 'unchanged'],
] as const

export function resultText(row: LotDownload) {
  if (row.status === 'failed') {
    return `failed: ${row.error ?? 'no reason given'}. No lot changed.`
  }
  const summary = row.summary
  if (summary === null) {
    return row.status
  }
  const parts = summary.lots === undefined ? [] : [`${counted(summary.lots, 'lots')} recorded`]
  for (const [name, word] of COUNTS) {
    const count = summary[name]
    if (count !== undefined) {
      parts.push(`${countText(count)} ${word}`)
    }
  }
  if (summary.disagreements !== undefined && summary.disagreements > 0) {
    parts.push(counted(summary.disagreements, 'disagreements'))
  }
  const said = parts.join(', ')
  return summary.kept_error ? `${said}; the file was not kept: ${summary.kept_error}` : said
}

function isProblem(row: LotDownload) {
  return row.status === 'failed' || Boolean(row.summary?.kept_error)
}

const COLUMNS: Column<LotDownload>[] = [
  { key: 'asked', header: 'Asked', rem: 10, cell: (row) => istDateTime(row.created_ts) },
  { key: 'day', header: 'Day', rem: 7.5, cell: (row) => row.date ?? '' },
  { key: 'status', header: 'Status', rem: 7, cell: (row) => row.status },
  {
    key: 'result',
    header: 'Result',
    rem: 30,
    text: 'wrap',
    cell: (row) => <span className={isProblem(row) ? styles.problem : undefined}>{resultText(row)}</span>,
  },
]

export function LotDownloads({
  pages,
  refresh,
}: {
  pages: UseInfiniteQueryResult<Pages<LotDownload>>
  refresh: LotRefresh | undefined
}) {
  return (
    <>
      <Panel title="Dhan downloads">
        {refresh ? (
          <AskLotRefresh refresh={refresh} wording={DOWNLOAD} alsoRefresh={[lotDaysKey]} />
        ) : (
          <div className={styles.tools}>
            <button type="button" disabled>
              {DOWNLOAD.button}
            </button>
            <p className={styles.note}>Whether a download is set up could not be read.</p>
          </div>
        )}
        <VirtualTable
          label="Dhan downloads"
          columns={COLUMNS}
          rows={rowsOf(pages.data)}
          rowKey={(row) => row.job_id}
          empty="Dhan's file has not been downloaded yet"
        />
      </Panel>
      <More pages={pages} noun="downloads" />
    </>
  )
}
