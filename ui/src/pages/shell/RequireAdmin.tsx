import { Navigate, Outlet } from '@tanstack/react-router'
import { useMe } from '../../api/queries/admin'

export function RequireAdmin() {
  const me = useMe()
  if (!me.data) {
    return null
  }
  if (me.data.user.role !== 'admin') {
    return <Navigate to="/" />
  }
  return <Outlet />
}
