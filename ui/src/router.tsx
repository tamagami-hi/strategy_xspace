import { type RouterHistory, createRootRoute, createRoute, createRouter } from '@tanstack/react-router'
import { AdminCostsPage } from './pages/admin/AdminCostsPage'
import { AdminHolidaysPage } from './pages/admin/AdminHolidaysPage'
import { AdminRatesPage } from './pages/admin/AdminRatesPage'
import { AdminUsersPage } from './pages/admin/AdminUsersPage'
import { HomePage } from './pages/home/HomePage'
import { AppShell } from './pages/shell/AppShell'

const rootRoute = createRootRoute({ component: AppShell })

const homeRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/',
  component: HomePage,
})

const adminRoutes = [
  ['/admin/users', AdminUsersPage],
  ['/admin/rates', AdminRatesPage],
  ['/admin/holidays', AdminHolidaysPage],
  ['/admin/costs', AdminCostsPage],
] as const
const routeTree = rootRoute.addChildren([
  homeRoute,
  ...adminRoutes.map(([path, component]) => createRoute({ getParentRoute: () => rootRoute, path, component })),
])

export function createAppRouter(history?: RouterHistory) {
  return createRouter({ routeTree, history })
}

declare module '@tanstack/react-router' {
  interface Register {
    router: ReturnType<typeof createAppRouter>
  }
}
