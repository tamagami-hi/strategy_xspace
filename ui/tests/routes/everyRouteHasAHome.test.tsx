import { describe, expect, it } from 'vitest'
import { BELOW } from '../../src/pages/shell/crumbs'
import { searchItems } from '../../src/pages/shell/searchItems'
import { MENU } from '../../src/pages/shell/SideMenu'
import { createAppRouter } from '../../src/router'

const OUTSIDE_THE_SHELL = ['/login', '/change-password']

const KNOWN_GAPS_IN_THE_MENU: readonly string[] = []

const KNOWN_DETAIL_PARENTS_MISSING: readonly string[] = []

const NO_NAMED_RESULTS = { runs: [], sweeps: [], strategies: [], analyses: [] }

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
  const parent = BELOW.find(([below]) => below === path)?.[1] ?? parentOfDetail(path)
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
    for (const known of ['/', '/docs', '/runs', '/runs/$id', '/strategies/$id/v/$version', '/simulator', '/admin/users', '/admin/users/$id']) {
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

  it('has a search that lists every menu page, and no admin page for a plain user', () => {
    const listed = (admin: boolean) => searchItems('', admin, NO_NAMED_RESULTS).map((found) => found.href)
    expect(listed(true)).toEqual(menuPaths())
    const plain = MENU.filter((group) => !group.admin).flatMap((group) => group.items.map((item) => item.to as string))
    expect(listed(false)).toEqual(plain)
    expect(listed(false).filter((path) => path.startsWith('/admin'))).toEqual([])
  })
})
