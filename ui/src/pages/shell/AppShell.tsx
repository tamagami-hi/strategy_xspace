import { Link, Outlet, useLocation } from '@tanstack/react-router'
import { useEffect, useMemo, useState } from 'react'
import { useMe } from '../../api/queries/admin'
import { isFirstRead } from '../../api/queries/firstRead'
import { usePlotlyPreload } from '../../charts/usePlotlyPreload'
import { Drawer } from '../../components/Drawer'
import { CollapseIcon, ExpandIcon, MenuIcon } from '../../components/icons'
import homeStyles from '../../styles/home.module.css'
import styles from '../../styles/shell.module.css'
import { useAddressKeeper } from './addresses'
import { trailOf } from './crumbs'
import { JobIndicator } from './JobIndicator'
import { MarketChip } from './MarketChip'
import { useNarrow } from './narrow'
import { NoticeBell } from './NoticeBell'
import { HeaderSlot, Trail } from './PageHeader'
import { Search } from './Search'
import { SideMenu } from './SideMenu'
import { StatusStrip } from './StatusStrip'
import { ThemeSwitch } from './ThemeSwitch'
import { UserMenu } from './UserMenu'

const COLLAPSED = 'ssp-menu-collapsed'

function storedCollapse() {
  try {
    return localStorage.getItem(COLLAPSED) === 'true'
  } catch {
    return false
  }
}

function keepCollapse(collapsed: boolean) {
  try {
    if (collapsed) {
      localStorage.setItem(COLLAPSED, 'true')
    } else {
      localStorage.removeItem(COLLAPSED)
    }
  } catch {
    return
  }
}

function Brand() {
  return (
    <Link to="/" className={styles.brand}>
      <span className={styles.mark} aria-hidden="true">
        S
      </span>
      <span className={styles.brandName}>StrategySpace</span>
    </Link>
  )
}

function useCollapse() {
  const [collapsed, setCollapsed] = useState(storedCollapse)
  function toggle() {
    keepCollapse(!collapsed)
    setCollapsed(!collapsed)
  }
  return [collapsed, toggle] as const
}

function TopBar({ admin, username, drawer, onMenu }: { admin: boolean; username: string; drawer: boolean; onMenu: () => void }) {
  return (
    <div className={styles.bar}>
      <button
        type="button"
        data-variant="ghost"
        className={styles.menuButton}
        aria-label="Open the menu"
        aria-expanded={drawer}
        onClick={onMenu}
      >
        <MenuIcon />
      </button>
      <Search admin={admin} />
      <div className={styles.tools}>
        <MarketChip />
        <JobIndicator />
        <NoticeBell username={username} />
        <ThemeSwitch />
        <UserMenu username={username} />
      </div>
    </div>
  )
}

export function AppShell() {
  const me = useMe()
  const user = me.data?.user
  const admin = user?.role === 'admin'
  const [collapsed, toggle] = useCollapse()
  const [drawer, setDrawer] = useState(false)
  const [slot, setSlot] = useState<HTMLElement | null>(null)
  const [pageSlot, setPageSlot] = useState<HTMLElement | null>(null)
  const narrow = useNarrow()
  const { pathname } = useLocation()
  const trail = useMemo(() => trailOf(pathname), [pathname])
  useEffect(() => setDrawer(false), [pathname])
  useAddressKeeper()
  usePlotlyPreload(Boolean(user))
  if (isFirstRead(me)) {
    return <p className={homeStyles.note}>Checking the session…</p>
  }
  return (
    <div className={user ? styles.shell : styles.bare} data-collapsed={(user && collapsed) || undefined}>
      {user && (
        <aside className={styles.side}>
          <div className={styles.sideHead}>
            <Brand />
          </div>
          <SideMenu admin={admin} collapsed={collapsed} />
          <button
            type="button"
            data-variant="ghost"
            className={styles.collapse}
            aria-label={collapsed ? 'Expand the menu' : 'Collapse the menu'}
            onClick={toggle}
          >
            {collapsed ? <ExpandIcon /> : <CollapseIcon />}
          </button>
        </aside>
      )}
      {user && (
        <Drawer label="Menu" side="left" open={drawer} onClose={() => setDrawer(false)}>
          <SideMenu admin={admin} onNavigate={() => setDrawer(false)} />
        </Drawer>
      )}
      <div className={styles.main}>
        {user && (
          <header className={styles.topBar}>
            <TopBar admin={admin} username={user.username} drawer={drawer} onMenu={() => setDrawer(true)} />
            <div ref={setSlot} className={styles.headerSlot} />
          </header>
        )}
        {user && <StatusStrip admin={admin} />}
        <main className={user ? styles.content : undefined}>
          {user && <div ref={setPageSlot} className={styles.pageSlot} />}
          <HeaderSlot.Provider value={user ? (narrow ? pageSlot : slot) : null}>
            <Trail.Provider value={trail}>
              <Outlet />
            </Trail.Provider>
          </HeaderSlot.Provider>
        </main>
      </div>
    </div>
  )
}
