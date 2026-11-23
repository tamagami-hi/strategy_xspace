import { useNavigate } from '@tanstack/react-router'
import { Menu } from '../../components/Menu'
import { ChevronDownIcon, UserIcon } from '../../components/icons'
import styles from '../../styles/shell.module.css'
import { useSignOut } from './signOut'

export function UserMenu({ username }: { username: string }) {
  const navigate = useNavigate()
  const signOut = useSignOut()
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
        { label: 'Sign out', onSelect: signOut },
      ]}
    />
  )
}
