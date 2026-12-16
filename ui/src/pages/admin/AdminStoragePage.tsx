import { Link } from '@tanstack/react-router'
import { useStorage } from '../../api/queries/admin'
import type { Disk } from '../../api/types/admin'
import styles from '../../styles/admin.module.css'
import shared from '../../styles/components.module.css'
import { bytesText, storeText } from './format'
import { MemoryPanel } from './MemoryPanel'
import { StoreBudget } from './StoreBudget'
import { StoreDays } from './StoreDays'
import { StoreTranscode } from './StoreTranscode'
import { WideTable } from './WideTable'
import { ReadFailure } from '../../components/ReadFailure'
import { problemsOf } from './Problems'

const UNMEASURED = 'not measured'

function measured(bytes: number | null) {
  return bytes === null ? UNMEASURED : bytesText(bytes)
}

function Disks({ disks }: { disks: Disk[] }) {
  return (
    <fieldset className={styles.panel}>
      <legend>Disks</legend>
      <WideTable>
        <thead>
          <tr>
            <th>Folder</th>
            <th className={styles.figure}>Free</th>
            <th className={styles.figure}>Size</th>
          </tr>
        </thead>
        <tbody>
          {disks.map((disk) => (
            <tr key={disk.path}>
              <td>{disk.path}</td>
              <td className={styles.figure}>{measured(disk.free_bytes)}</td>
              <td className={styles.figure}>{measured(disk.total_bytes)}</td>
            </tr>
          ))}
        </tbody>
      </WideTable>
      <Link to="/admin/usage">Storage per user</Link>
    </fieldset>
  )
}

export function AdminStoragePage() {
  const storage = useStorage()
  const data = storage.data
  return (
    <section className={styles.page} aria-label="Storage">
      <h2 className={shared.visuallyHidden}>Storage</h2>
      <ReadFailure what="The storage" query={storage} alone={problemsOf} />
      {data && (
        <>
          <p className={styles.lead}>{storeText(data.store)}</p>
          <div className={styles.sections}>
            <StoreBudget store={data.store} />
            <StoreTranscode configured={data.store.configured} />
          </div>
          <div className={styles.sections}>
            <Disks disks={data.disks} />
            <MemoryPanel memory={data.memory} />
          </div>
          <StoreDays days={data.store.days} />
        </>
      )}
    </section>
  )
}
