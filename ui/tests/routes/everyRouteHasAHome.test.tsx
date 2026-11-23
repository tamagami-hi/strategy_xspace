import { describe, expect, it } from 'vitest'
import { MENU } from '../../src/pages/shell/SideMenu'
import { createAppRouter } from '../../src/router'

const OUTSIDE_THE_SHELL = ['/login', '/change-password']

const KNOWN_GAPS_IN_THE_MENU: readonly string[] = [
  '/analyses',
  '/admin/usage',
  '/admin/audit',
  '/admin/storage',
  '/admin/holidays',
  '/admin/events',
  '/admin/costs/charges',
  '/admin/costs/sessions',
  '/admin/costs/plans',
  '/admin/rates',
  '/admin/settings',
  '/admin/health',
]

const KNOWN_DETAIL_PARENTS_MISSING: readonly string[] = ['/analyses/$id']

const SEARCH_MODULES = import.meta.glob('../../src/pages/shell/*Search*.tsx')
const SEARCH_IS_BUILT = Object.keys(SEARCH_MODULES).length > 0

function routePaths() {
  return Object.keys(createAppRouter().routesByPath)
}

function menuPaths() {
  return MENU.flatMap((group) => group.items.map((item) => item.to as string))
}

function parentOfDetail(path: string) {
  const segments = path.split('/')
  const end = segments.findIndex((segment) => segment.startsWith('$') || segment === 'new')
  return end === -1 ? undefined : segments.slice(0, end).join('/') || '/'
}

function homeOf(path: string): 'menu' | 'detail' | 'none' {
  if (menuPaths().includes(path)) {
    return 'menu'
  }
  const parent = parentOfDetail(path)
  if (parent !== undefined && menuPaths().includes(parent)) {
    return 'detail'
  }
  return 'none'
}

function homeless() {
  return routePaths().filter((path) => !OUTSIDE_THE_SHELL.includes(path) && homeOf(path) === 'none')
}

describe('every route has a home', () => {
  it('walks a route tree that holds the pages it should', () => {
    const paths = routePaths()
    for (const known of ['/', '/runs', '/runs/$id', '/strategies/$id/v/$version', '/admin/users', '/admin/users/$id']) {
      expect(paths).toContain(known)
    }
  })

  it('finds a home for every route but the listed gaps', () => {
    expect(homeless().sort()).toEqual([...KNOWN_GAPS_IN_THE_MENU, ...KNOWN_DETAIL_PARENTS_MISSING].sort())
  })

  it('lists no gap that has since found its home, so shell empties the list', () => {
    const stale = [...KNOWN_GAPS_IN_THE_MENU, ...KNOWN_DETAIL_PARENTS_MISSING].filter((path) => homeOf(path) !== 'none')
    expect(stale).toEqual([])
  })

  it('lists no gap for a route that no longer exists', () => {
    const paths = routePaths()
    expect([...KNOWN_GAPS_IN_THE_MENU, ...KNOWN_DETAIL_PARENTS_MISSING].filter((path) => !paths.includes(path))).toEqual([])
  })

  it('gives every menu entry a route', () => {
    const paths = routePaths()
    expect(menuPaths().filter((path) => !paths.includes(path))).toEqual([])
  })

  it('names each admin page of the menu inside the admin group only', () => {
    const adminGroups = MENU.filter((group) => group.admin)
    const inAdmin = adminGroups.flatMap((group) => group.items.map((item) => item.to as string))
    const outside = MENU.filter((group) => !group.admin).flatMap((group) => group.items.map((item) => item.to as string))
    expect(outside.filter((path) => path.startsWith('/admin'))).toEqual([])
    expect(inAdmin.every((path) => path.startsWith('/admin'))).toBe(true)
  })

  it('has a search that lists every menu page once shell builds it', () => {
    expect(SEARCH_IS_BUILT, 'shell has built search: replace this test with one that reads its entries').toBe(false)
  })
})
