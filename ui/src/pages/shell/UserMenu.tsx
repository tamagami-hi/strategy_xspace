import { useNavigate } from '@tanstack/react-router'
import { useLogout } from '../../api/queries/session'
import { Menu } from '../../components/Menu'
import { ChevronDownIcon, UserIcon } from '../../components/icons'
import styles from '../../styles/shell.module.css'

export function UserMenu({ username }: { username: string }) {
  const logout = useLogout()
  const navigate = useNavigate()
  return (
    <Menu
      label={`Account: ${username}`}
      button={
        <>
          <UserIcon />
          <span className={styles.userName}>{username}</span>
          <ChevronDownIcon />
        </>
      }
      items={[
        { label: 'Change password', onSelect: () => void navigate({ to: '/change-password' }) },
        {
          label: 'Sign out',
          onSelect: () => logout.mutate(undefined, { onSuccess: () => void navigate({ to: '/login' }) }),
        },
      ]}
    />
  )
}
