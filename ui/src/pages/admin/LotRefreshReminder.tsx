import { Link } from '@tanstack/react-router'
import { useMe } from '../../api/queries/admin'
import { failedText } from './LotRefreshLine'

export function LotRefreshReminder() {
  const me = useMe()
  const failed = me.data?.reminders.find((each) => each.kind === 'lot_refresh_failed')
  if (!failed) {
    return null
  }
  return (
    <p role="alert">
      The lot refresh {failedText(failed.failed_ts, failed.error)} <Link to="/admin/market">Open the market page</Link>
    </p>
  )
}
