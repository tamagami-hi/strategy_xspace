import { Link } from '@tanstack/react-router'
import { useStorage } from '../../api/queries/admin'
import type { Disk } from '../../api/types/admin'
import styles from '../../styles/admin.module.css'
import { bytesText, storeText } from './format'
import { Problems } from './Problems'
import { StoreBudget } from './StoreBudget'
import { StoreDays } from './StoreDays'
import { StoreTranscode } from './StoreTranscode'
import { WideTable } from './WideTable'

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
            <th>Free</th>
            <th>Size</th>
          </tr>
        </thead>
        <tbody>
          {disks.map((disk) => (
            <tr key={disk.path}>
              <td>{disk.path}</td>
              <td>{measured(disk.free_bytes)}</td>
              <td>{measured(disk.total_bytes)}</td>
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
      <h2>Storage</h2>
      <Problems error={storage.error} />
      {data && (
        <>
          <p>{storeText(data.store)}</p>
          <div className={styles.sections}>
            <StoreBudget store={data.store} />
            <StoreTranscode configured={data.store.configured} />
          </div>
          <Disks disks={data.disks} />
          <StoreDays days={data.store.days} />
        </>
      )}
    </section>
  )
}
