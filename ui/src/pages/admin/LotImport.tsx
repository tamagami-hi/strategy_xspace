import { useState } from 'react'
import { useLotImport } from '../../api/queries/admin'
import type { Problem } from '../../api/types'
import type { LotConflict, LotsImported } from '../../api/types/admin'
import { counted } from '../../format/counts'
import styles from '../../styles/admin.module.css'
import { useConfirm } from './Confirm'
import { bytesText } from './format'
import { Problems } from './Problems'

function importedText(done: LotsImported) {
  return (
    `Imported ${counted(done.symbols, 'symbols')} over ${done.months.join(', ')}: ${counted(done.inserted, 'rows')} added, ` +
    `each unverified until verified, ${done.unchanged} unchanged, ${counted(done.index_rows_left, 'index rows')} left out`
  )
}

function conflictText(detail: Problem) {
  const conflict = detail as LotConflict
  const name = conflict.instrument_kind === 'stock_option' ? `${conflict.underlying}'s options` : conflict.underlying
  return `${name} from ${conflict.first_expiry}: the table says ${conflict.lot_size}, the file says ${conflict.file_lot_size}`
}

export function LotImport() {
  const importing = useLotImport()
  const { ask, question } = useConfirm()
  const [file, setFile] = useState<File | null>(null)
  function start() {
    if (file) {
      ask(
        `Import ${file.name} (${bytesText(file.size)}): NSE's stock lot sizes by contract month, each new row unverified until verified.`,
        () => importing.mutate(file),
      )
    }
  }
  return (
    <div className={styles.box}>
      <div className={styles.tools}>
        <label>
          NSE fo_mktlots.csv
          <input
            type="file"
            accept=".csv,text/csv"
            onChange={(event) => setFile(event.target.files?.[0] ?? null)}
          />
        </label>
        <button type="button" disabled={file === null || importing.isPending} onClick={start}>
          Import the file
        </button>
      </div>
      <Problems error={importing.error} detailText={conflictText} />
      {importing.isSuccess && <p role="status">{importedText(importing.data)}</p>}
      {question}
    </div>
  )
}
