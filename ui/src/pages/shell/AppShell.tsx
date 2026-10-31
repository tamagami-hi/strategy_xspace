import { Link, Outlet, useNavigate } from '@tanstack/react-router'
import { useMe } from '../../api/queries/admin'
import { useLogout } from '../../api/queries/session'
import styles from '../../styles/shell.module.css'
import { MarketBanner } from './MarketBanner'

function SignedIn({ username, admin }: { username: string; admin: boolean }) {
  const logout = useLogout()
  const navigate = useNavigate()
  return (
    <>
      <nav className={styles.nav} aria-label="Pages">
        <Link to="/strategies">Strategies</Link>
        <Link to="/strategies/new">New strategy</Link>
        <Link to="/jobs">Jobs</Link>
        {admin && <Link to="/admin/users">Admin</Link>}
      </nav>
      <span className={styles.user}>{username}</span>
      <button type="button" onClick={() => logout.mutate(undefined, { onSuccess: () => navigate({ to: '/login' }) })}>
        Sign out
      </button>
    </>
  )
}

export function AppShell() {
  const me = useMe()
  const user = me.data?.user
  return (
    <div className={styles.shell}>
      <header className={styles.topBar}>
        <h1 className={styles.title}>
          <Link to="/">StrategySpace</Link>
        </h1>
        {user && <SignedIn username={user.username} admin={user.role === 'admin'} />}
      </header>
      {user && <MarketBanner />}
      <main className={styles.content}>
        <Outlet />
      </main>
    </div>
  )
}
