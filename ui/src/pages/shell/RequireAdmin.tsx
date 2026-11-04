import { Link, Navigate, Outlet } from '@tanstack/react-router'
import { useMe } from '../../api/queries/admin'
import styles from '../../styles/shell.module.css'

const PAGES = [
  ['/admin/users', 'Users'],
  ['/admin/usage', 'Usage'],
  ['/admin/jobs', 'All jobs'],
  ['/admin/storage', 'Storage'],
  ['/admin/costs', 'Costs'],
  ['/admin/rates', 'Rates'],
  ['/admin/holidays', 'Holidays'],
  ['/admin/events', 'Events'],
  ['/admin/settings', 'Settings'],
  ['/admin/market', 'Market'],
  ['/admin/audit', 'Audit'],
] as const

export function RequireAdmin() {
  const me = useMe()
  if (!me.data) {
    return null
  }
  if (me.data.user.role !== 'admin') {
    return <Navigate to="/" />
  }
  return (
    <>
      <nav className={styles.adminNav} aria-label="Admin pages">
        {PAGES.map(([to, name]) => (
          <Link key={to} to={to}>
            {name}
          </Link>
        ))}
      </nav>
      <Outlet />
    </>
  )
}
