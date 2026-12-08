import styles from '../../styles/shell.module.css'
import { LotRefreshReminder } from '../admin/LotRefreshReminder'
import { RateImportReminder, RateReminder } from '../admin/RateReminder'
import { MarketBanner } from './MarketBanner'

export function StatusStrip({ admin }: { admin: boolean }) {
  return (
    <div className={styles.strip}>
      <MarketBanner />
      {admin && <RateReminder />}
      {admin && <LotRefreshReminder />}
      {admin && <RateImportReminder />}
    </div>
  )
}
