import { Link, Outlet, useLocation } from '@tanstack/react-router'
import { useEffect, useState } from 'react'
import { useMe } from '../../api/queries/admin'
import { isFirstRead } from '../../api/queries/firstRead'
import { usePlotlyPreload } from '../../charts/usePlotlyPreload'
import { Drawer } from '../../components/Drawer'
import { CollapseIcon, ExpandIcon, MenuIcon } from '../../components/icons'
import homeStyles from '../../styles/home.module.css'
import styles from '../../styles/shell.module.css'
import { JobIndicator } from './JobIndicator'
import { HeaderSlot } from './PageHeader'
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
    setCollapsed((was) => {
      keepCollapse(!was)
      return !was
    })
  }
  return [collapsed, toggle] as const
}

export function AppShell() {
  const me = useMe()
  const user = me.data?.user
  const admin = user?.role === 'admin'
  const [collapsed, toggle] = useCollapse()
  const [drawer, setDrawer] = useState(false)
  const [slot, setSlot] = useState<HTMLElement | null>(null)
  const { pathname } = useLocation()
  useEffect(() => setDrawer(false), [pathname])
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
            <button
              type="button"
              data-variant="ghost"
              className={styles.menuButton}
              aria-label="Open the menu"
              aria-expanded={drawer}
              onClick={() => setDrawer(true)}
            >
              <MenuIcon />
            </button>
            <div ref={setSlot} className={styles.headerSlot} />
            <div className={styles.tools}>
              <JobIndicator />
              <ThemeSwitch />
              <UserMenu username={user.username} />
            </div>
          </header>
        )}
        {user && <StatusStrip admin={admin} />}
        <main className={user ? styles.content : undefined}>
          <HeaderSlot.Provider value={user ? slot : null}>
            <Outlet />
          </HeaderSlot.Provider>
        </main>
      </div>
    </div>
  )
}
