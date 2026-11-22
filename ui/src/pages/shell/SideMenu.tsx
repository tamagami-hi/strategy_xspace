import { Link, useLocation } from '@tanstack/react-router'
import type { ReactNode } from 'react'
import {
  CompareIcon,
  CostsIcon,
  JobsIcon,
  MarketIcon,
  OverviewIcon,
  PeopleIcon,
  ReplayIcon,
  RunsIcon,
  SharedIcon,
  StrategiesIcon,
  SweepsIcon,
  SystemIcon,
} from '../../components/icons'
import styles from '../../styles/shell.module.css'

type Path =
  | '/'
  | '/strategies'
  | '/runs'
  | '/sweeps'
  | '/compare'
  | '/replay'
  | '/jobs'
  | '/shared'
  | '/admin/users'
  | '/admin/market'
  | '/admin/costs'
  | '/admin/jobs'

interface Item {
  to: Path
  name: string
  icon: ReactNode
  also?: readonly string[]
}

export function isActive(item: Item, pathname: string) {
  if (item.to === '/') {
    return pathname === '/'
  }
  return [item.to, ...(item.also ?? [])].some((path) => pathname === path || pathname.startsWith(`${path}/`))
}

export const MENU: readonly { group: string; admin?: boolean; items: readonly Item[] }[] = [
  { group: 'Overview', items: [{ to: '/', name: 'Overview', icon: <OverviewIcon /> }] },
  { group: 'Build', items: [{ to: '/strategies', name: 'Strategies', icon: <StrategiesIcon /> }] },
  {
    group: 'Test',
    items: [
      { to: '/runs', name: 'Runs', icon: <RunsIcon /> },
      { to: '/sweeps', name: 'Sweeps', icon: <SweepsIcon /> },
      { to: '/compare', name: 'Compare', icon: <CompareIcon /> },
      { to: '/replay', name: 'Replay', icon: <ReplayIcon /> },
    ],
  },
  {
    group: 'Activity',
    items: [
      { to: '/jobs', name: 'Jobs', icon: <JobsIcon /> },
      { to: '/shared', name: 'Shared with me', icon: <SharedIcon /> },
    ],
  },
  {
    group: 'Admin',
    admin: true,
    items: [
      { to: '/admin/users', name: 'People', icon: <PeopleIcon />, also: ['/admin/usage', '/admin/audit'] },
      {
        to: '/admin/market',
        name: 'Market data',
        icon: <MarketIcon />,
        also: ['/admin/storage', '/admin/holidays', '/admin/events'],
      },
      { to: '/admin/costs', name: 'Costs and rates', icon: <CostsIcon />, also: ['/admin/rates'] },
      { to: '/admin/jobs', name: 'System', icon: <SystemIcon />, also: ['/admin/settings', '/admin/health'] },
    ],
  },
]

export function SideMenu({
  admin,
  collapsed = false,
  onNavigate,
}: {
  admin: boolean
  collapsed?: boolean
  onNavigate?: () => void
}) {
  const { pathname } = useLocation()
  return (
    <nav className={styles.menu} aria-label="Pages" data-collapsed={collapsed || undefined}>
      {MENU.filter((each) => admin || !each.admin).map(({ group, items }) => (
        <div key={group} role="group" aria-labelledby={`menu-${group}`} className={styles.menuGroup}>
          <p id={`menu-${group}`} className={styles.menuHeading}>
            {group}
          </p>
          {items.map((item) => (
            <Link
              key={item.to}
              to={item.to}
              className={styles.menuItem}
              activeOptions={{ exact: true }}
              aria-current={isActive(item, pathname) ? 'page' : undefined}
              title={collapsed ? item.name : undefined}
              onClick={onNavigate}
            >
              {item.icon}
              <span className={styles.menuLabel}>{item.name}</span>
            </Link>
          ))}
        </div>
      ))}
    </nav>
  )
}
