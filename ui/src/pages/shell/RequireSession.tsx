import { Navigate, Outlet } from '@tanstack/react-router'
import { ApiError } from '../../api/client'
import { useMe } from '../../api/queries/admin'
import styles from '../../styles/home.module.css'

export function RequireSession() {
  const me = useMe()
  if (me.isPending) {
    return <p className={styles.note}>Checking the session…</p>
  }
  if (me.error instanceof ApiError && me.error.status === 401) {
    return <Navigate to="/login" />
  }
  if (me.data === undefined) {
    return <p className={styles.problem}>{me.error?.message}</p>
  }
  if (me.data.user.must_change_password) {
    return <Navigate to="/change-password" />
  }
  return <Outlet />
}
