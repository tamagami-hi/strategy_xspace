import type { ReactNode } from 'react'
import {
  AnalysesIcon,
  AuditIcon,
  CompareIcon,
  CostsIcon,
  DocsIcon,
  EventsIcon,
  HealthIcon,
  HolidaysIcon,
  JobsIcon,
  KeyIcon,
  LotsIcon,
  MarketIcon,
  NewIcon,
  OverviewIcon,
  PeopleIcon,
  PlansIcon,
  RateIcon,
  ReplayIcon,
  RunsIcon,
  SessionsIcon,
  SettingsIcon,
  ConnectionsIcon,
  SharedIcon,
  SimulatorIcon,
  ShareIcon,
  SpecialSessionIcon,
  StoreIcon,
  StrategiesIcon,
  SweepsIcon,
  SystemIcon,
  UsageIcon,
  WhatIfIcon,
} from '../../components/icons'
import { ADMIN_GROUPS, type AdminPath } from '../admin/adminPages'

export type MenuPath =
  | '/'
  | '/strategies'
  | '/strategies/new'
  | '/runs/new'
  | '/runs'
  | '/sweeps/new'
  | '/sweeps'
  | '/analyses'
  | '/compare'
  | '/replay'
  | '/simulator'
  | '/what-if'
  | '/jobs'
  | '/shared'
  | '/share'
  | '/docs'
  | '/change-password'
  | AdminPath

export interface MenuEntry {
  to: MenuPath
  name: string
  icon: ReactNode
}

export interface MenuGroup {
  group: string
  admin?: boolean
  items: readonly MenuEntry[]
}

const ADMIN_ICONS: Record<AdminPath, ReactNode> = {
  '/admin/users': <PeopleIcon />,
  '/admin/usage': <UsageIcon />,
  '/admin/audit': <AuditIcon />,
  '/admin/market': <MarketIcon />,
  '/admin/lot-days': <LotsIcon />,
  '/admin/storage': <StoreIcon />,
  '/admin/holidays': <HolidaysIcon />,
  '/admin/special-sessions': <SpecialSessionIcon />,
  '/admin/events': <EventsIcon />,
  '/admin/costs': <LotsIcon />,
  '/admin/costs/splits': <LotsIcon />,
  '/admin/costs/charges': <CostsIcon />,
  '/admin/costs/sessions': <SessionsIcon />,
  '/admin/costs/plans': <PlansIcon />,
  '/admin/costs/freezes': <PlansIcon />,
  '/admin/rates': <RateIcon />,
  '/admin/jobs': <SystemIcon />,
  '/admin/settings': <SettingsIcon />,
  '/admin/claude': <ConnectionsIcon />,
  '/admin/health': <HealthIcon />,
}

export const ADMIN_MENU: readonly MenuGroup[] = ADMIN_GROUPS.map(({ name, pages }) => ({
  group: name,
  admin: true,
  items: pages.map(([to, page]) => ({ to, name: page, icon: ADMIN_ICONS[to] })),
}))

export const MENU: readonly MenuGroup[] = [
  { group: 'Dashboard', items: [{ to: '/', name: 'Home', icon: <OverviewIcon /> }] },
  {
    group: 'Build',
    items: [
      { to: '/strategies', name: 'Strategies', icon: <StrategiesIcon /> },
      { to: '/strategies/new', name: 'New strategy', icon: <NewIcon /> },
    ],
  },
  {
    group: 'Explore',
    items: [
      { to: '/replay', name: 'Replay', icon: <ReplayIcon /> },
      { to: '/simulator', name: 'Simulator', icon: <SimulatorIcon /> },
      { to: '/what-if', name: 'What if', icon: <WhatIfIcon /> },
    ],
  },
  {
    group: 'Test',
    items: [
      { to: '/runs/new', name: 'New run', icon: <NewIcon /> },
      { to: '/runs', name: 'Runs', icon: <RunsIcon /> },
      { to: '/sweeps/new', name: 'New sweep', icon: <NewIcon /> },
      { to: '/sweeps', name: 'Sweeps', icon: <SweepsIcon /> },
      { to: '/analyses', name: 'Analyses', icon: <AnalysesIcon /> },
      { to: '/compare', name: 'Compare', icon: <CompareIcon /> },
    ],
  },
  {
    group: 'Activity',
    items: [
      { to: '/jobs', name: 'Jobs', icon: <JobsIcon /> },
      { to: '/shared', name: 'Shared with me', icon: <SharedIcon /> },
      { to: '/share', name: 'Share', icon: <ShareIcon /> },
    ],
  },
  ...ADMIN_MENU,
  { group: 'Help', items: [{ to: '/docs', name: 'Docs', icon: <DocsIcon /> }] },
  { group: 'Account', items: [{ to: '/change-password', name: 'Change password', icon: <KeyIcon /> }] },
]

export const QUICK_NEW = [
  { to: '/strategies/new', name: 'Strategy' },
  { to: '/runs/new', name: 'Run' },
  { to: '/sweeps/new', name: 'Sweep' },
] as const satisfies readonly { to: MenuPath; name: string }[]

export function menuFor(admin: boolean): readonly MenuGroup[] {
  return MENU.filter((group) => admin || !group.admin)
}

function covers(path: string, pathname: string) {
  return path === '/' ? pathname === '/' : pathname === path || pathname.startsWith(`${path}/`)
}

export function activeEntry(pathname: string): MenuPath | null {
  const trimmed = pathname.length > 1 ? pathname.replace(/\/+$/, '') : pathname
  const found = MENU.flatMap((group) => group.items)
    .map((item) => item.to)
    .filter((path) => covers(path, trimmed))
    .toSorted((one, other) => other.length - one.length)
  return found[0] ?? null
}
