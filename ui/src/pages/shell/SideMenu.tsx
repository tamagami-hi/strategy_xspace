import { Link, useLocation } from '@tanstack/react-router'
import { type ReactNode, useId } from 'react'
import { ChevronDownIcon, PlusIcon, SignOutIcon } from '../../components/icons'
import styles from '../../styles/menu.module.css'
import { type Addresses, useKeptAddresses } from './addresses'
import { useFolded } from './folded'
import { type MenuGroup, type MenuPath, QUICK_NEW, activeEntry, menuFor } from './menu'
import { useSignOut } from './signOut'

export { MENU } from './menu'

const AFTER_ADMIN: readonly string[] = ['Help', 'Account']

interface Shown {
  active: MenuPath | null
  collapsed: boolean
  addresses: Addresses
  onNavigate?: () => void
}

function Entries({ group, shown }: { group: MenuGroup; shown: Shown }) {
  return group.items.map((item) => (
    <Link
      key={item.to}
      to={item.to}
      search={shown.addresses[item.to]}
      className={styles.menuItem}
      activeOptions={{ exact: true }}
      aria-current={item.to === shown.active ? 'page' : undefined}
      title={shown.collapsed ? item.name : undefined}
      onClick={shown.onNavigate}
    >
      {item.icon}
      <span className={styles.menuLabel}>{item.name}</span>
    </Link>
  ))
}

function Group({
  group,
  shown,
  folded,
  onFold,
  children,
}: {
  group: MenuGroup
  shown: Shown
  folded: boolean
  onFold: () => void
  children?: ReactNode
}) {
  const id = useId()
  const open = shown.collapsed || !folded
  const headed = group.group !== 'Dashboard'
  return (
    <div
      role="group"
      aria-labelledby={headed ? `${id}-name` : undefined}
      aria-label={headed ? undefined : group.group}
      className={styles.menuGroup}
      data-nested={group.admin || undefined}
    >
      {headed && shown.collapsed && (
        <p id={`${id}-name`} className={styles.menuHeading}>
          {group.group}
        </p>
      )}
      {headed && !shown.collapsed && (
        <button
          id={`${id}-name`}
          type="button"
          className={styles.menuToggle}
          aria-expanded={open}
          aria-controls={`${id}-items`}
          onClick={onFold}
        >
          <span>{group.group}</span>
          <ChevronDownIcon />
        </button>
      )}
      <div id={`${id}-items`} className={styles.menuItems} hidden={!open}>
        <Entries group={group} shown={shown} />
        {children}
      </div>
    </div>
  )
}

function QuickNew({ shown }: { shown: Shown }) {
  return (
    <div role="group" aria-label="New" className={styles.quick} data-collapsed={shown.collapsed || undefined}>
      {QUICK_NEW.map(({ to, name }) => (
        <Link
          key={to}
          to={to}
          search={shown.addresses[to]}
          className={styles.quickItem}
          title={shown.collapsed ? `New ${name.toLowerCase()}` : undefined}
          onClick={shown.onNavigate}
        >
          <PlusIcon />
          <span className={styles.menuLabel}>{name}</span>
        </Link>
      ))}
    </div>
  )
}

function SignOut({ shown }: { shown: Shown }) {
  const signOut = useSignOut()
  return (
    <button
      type="button"
      data-variant="ghost"
      className={styles.menuItem}
      title={shown.collapsed ? 'Sign out' : undefined}
      onClick={signOut}
    >
      <SignOutIcon />
      <span className={styles.menuLabel}>Sign out</span>
    </button>
  )
}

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
  const [folded, fold] = useFolded()
  const addresses = useKeptAddresses()
  const shown: Shown = { active: activeEntry(pathname), collapsed, addresses, onNavigate }
  const groups = menuFor(admin)
  const group = (each: MenuGroup, children?: ReactNode) => (
    <Group
      key={each.group}
      group={each}
      shown={shown}
      folded={folded.includes(each.group)}
      onFold={() => fold(each.group)}
    >
      {children}
    </Group>
  )
  const adminGroups = groups.filter((each) => each.admin)
  const last = groups.filter((each) => AFTER_ADMIN.includes(each.group))
  return (
    <>
      <QuickNew shown={shown} />
      <nav className={styles.menu} aria-label="Pages" data-collapsed={collapsed || undefined}>
        {groups.filter((each) => !each.admin && !AFTER_ADMIN.includes(each.group)).map((each) => group(each))}
        {adminGroups.length > 0 && (
          <div role="group" aria-label="Admin" className={styles.menuSection}>
            <p className={styles.menuHeading} aria-hidden="true">
              Admin
            </p>
            {adminGroups.map((each) => group(each))}
          </div>
        )}
        {last.map((each) => group(each, each.group === 'Account' ? <SignOut shown={shown} /> : undefined))}
      </nav>
    </>
  )
}
