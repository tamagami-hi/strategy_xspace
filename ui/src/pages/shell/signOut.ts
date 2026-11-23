import { useNavigate } from '@tanstack/react-router'
import { useLogout } from '../../api/queries/session'

export function useSignOut() {
  const logout = useLogout()
  const navigate = useNavigate()
  return () => logout.mutate(undefined, { onSuccess: () => void navigate({ to: '/login' }) })
}
