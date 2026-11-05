import { Link, Outlet, useNavigate } from '@tanstack/react-router'
import { useMe } from '../../api/queries/admin'
import { useLogout } from '../../api/queries/session'
import styles from '../../styles/shell.module.css'
import { LotRefreshReminder } from '../admin/LotRefreshReminder'
import { RateReminder } from '../admin/RateReminder'
import { JobIndicator } from './JobIndicator'
import { MarketBanner } from './MarketBanner'
import { ThemeSwitch } from './ThemeSwitch'

function SideNavigation({ admin }: { admin: boolean }) {
  return (
    <nav className={styles.nav} aria-label="Pages">
      <Link to="/strategies" activeOptions={{ exact: true }}>
        Strategies
      </Link>
      <Link to="/strategies/new">New strategy</Link>
      <Link to="/runs">Runs</Link>
      <Link to="/shared">Shared with me</Link>
      <Link to="/replay">Replay</Link>
      <Link to="/jobs">Jobs</Link>
      {admin && <Link to="/admin/users">Admin</Link>}
    </nav>
  )
}

function SignedIn({ username }: { username: string }) {
  const logout = useLogout()
  const navigate = useNavigate()
  return (
    <>
      <JobIndicator />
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
        <ThemeSwitch />
        {user && <SignedIn username={user.username} />}
      </header>
      {user && <MarketBanner />}
      {user && <RateReminder />}
      {user?.role === 'admin' && <LotRefreshReminder />}
      <div className={styles.body}>
        {user && <SideNavigation admin={user.role === 'admin'} />}
        <main className={styles.content}>
          <Outlet />
        </main>
      </div>
    </div>
  )
}
