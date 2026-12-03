import { useState } from 'react'
import { marketKey, storageKey, useSend } from '../../api/queries/admin'
import type { Enforced, StoredDay } from '../../api/types/admin'
import { type Column, VirtualTable } from '../../components/VirtualTable'
import { istDateTime } from '../../format/time'
import styles from '../../styles/admin.module.css'
import { useConfirm } from './Confirm'
import { bytesText, enforcedText } from './format'
import { Problems } from './Problems'

export function StoreDays({ days }: { days: StoredDay[] }) {
  const { ask, question } = useConfirm()
  const evict = useSend<string[], Enforced>(
    'POST',
    () => '/api/v1/admin/store/evict',
    (dates) => ({ dates }),
    [storageKey, marketKey],
  )
  const [chosen, setChosen] = useState<string[]>([])
  function choose(date: string, wanted: boolean) {
    setChosen(wanted ? [...chosen, date] : chosen.filter((each) => each !== date))
  }
  function start() {
    ask(`Evict ${chosen.join(', ')} from the store. A day in use stays; a day evicted replays from the archive.`, () =>
      evict.mutate(chosen, { onSuccess: () => setChosen([]) }),
    )
  }
  const columns: Column<StoredDay>[] = [
    {
      key: 'choose',
      header: '',
      rem: 3.5,
      cell: (day) => (
        <input
          type="checkbox"
          aria-label={`Choose ${day.date}`}
          checked={chosen.includes(day.date)}
          onChange={(event) => choose(day.date, event.target.checked)}
        />
      ),
    },
    { key: 'date', header: 'Date', rem: 7.5, cell: (day) => day.date },
    { key: 'bytes', header: 'Size', rem: 7, cell: (day) => bytesText(day.bytes) },
    { key: 'replayed', header: 'Last replayed or built', rem: 11, cell: (day) => istDateTime(day.last_replayed_ts) },
  ]
  return (
    <fieldset className={styles.panel}>
      <legend>Days stored</legend>
      <VirtualTable label="Days stored" columns={columns} rows={days} rowKey={(day) => day.date} empty="No day is stored" />
      <div className={styles.tools}>
        <button type="button" disabled={chosen.length === 0 || evict.isPending} onClick={start}>
          Evict the chosen days
        </button>
      </div>
      <Problems error={evict.error} />
      {evict.isSuccess && <p role="status">Done: {enforcedText(evict.data)}</p>}
      {question}
    </fieldset>
  )
}
