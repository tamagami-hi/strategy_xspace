import { ADMIN_GROUPS } from '../admin/adminPages'
import { MENU, type MenuPath } from './menu'

export interface Crumb {
  name: string
  href?: string
}

export const BELOW = [
  ['/runs/new', '/runs'],
  ['/runs/$id', '/runs'],
  ['/sweeps/new', '/sweeps'],
  ['/sweeps/$id', '/sweeps'],
  ['/strategies/new', '/strategies'],
  ['/strategies/$id/v/$version', '/strategies'],
  ['/strategies/$id', '/strategies'],
  ['/analyses/$id', '/analyses'],
  ['/admin/users/$id', '/admin/users'],
] as const satisfies readonly (readonly [string, MenuPath])[]

function matches(pattern: string, pathname: string) {
  const source = pattern
    .split('/')
    .map((part) => (part.startsWith('$') ? '[^/]+' : part))
    .join('/')
  return new RegExp(`^${source}$`).test(pathname)
}

function entryName(path: MenuPath) {
  return MENU.flatMap((group) => group.items).find((item) => item.to === path)?.name ?? path
}

function adminTrail(pathname: string): Crumb[] | null {
  const group = ADMIN_GROUPS.find(({ pages }) => pages.some(([path]) => path === pathname))
  return group ? [{ name: 'Admin' }, { name: group.name, href: group.pages[0][0] }] : null
}

export function trailOf(pathname: string): Crumb[] {
  const trimmed = pathname.length > 1 ? pathname.replace(/\/+$/, '') : pathname
  const admin = adminTrail(trimmed)
  if (admin) {
    return admin
  }
  const below = BELOW.find(([pattern]) => matches(pattern, trimmed))
  if (!below) {
    return []
  }
  const parent = below[1]
  const above = (adminTrail(parent) ?? []).filter((crumb) => crumb.href !== parent)
  return [...above, { name: entryName(parent), href: parent }]
}
