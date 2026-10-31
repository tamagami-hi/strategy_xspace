import { type RouterHistory, createRootRoute, createRoute, createRouter } from '@tanstack/react-router'
import { AdminCostsPage } from './pages/admin/AdminCostsPage'
import { AdminHolidaysPage } from './pages/admin/AdminHolidaysPage'
import { AdminRatesPage } from './pages/admin/AdminRatesPage'
import { AdminUsersPage } from './pages/admin/AdminUsersPage'
import { HomePage } from './pages/home/HomePage'
import { JobsPage } from './pages/jobs/JobsPage'
import { ChangePasswordPage } from './pages/login/ChangePasswordPage'
import { LoginPage } from './pages/login/LoginPage'
import { RunResultPage } from './pages/runs/RunResultPage'
import { RunSetupPage } from './pages/runs/RunSetupPage'
import { AppShell } from './pages/shell/AppShell'
import { RequireSession } from './pages/shell/RequireSession'
import { StrategyEditorPage } from './pages/strategies/StrategyEditorPage'
import { StrategyListPage } from './pages/strategies/StrategyListPage'
const rootRoute = createRootRoute({ component: AppShell })
const loginRoute = createRoute({ getParentRoute: () => rootRoute, path: '/login', component: LoginPage })
const changePasswordRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/change-password',
  component: ChangePasswordPage,
})
const signedRoute = createRoute({ getParentRoute: () => rootRoute, id: 'signed', component: RequireSession })
const homeRoute = createRoute({
  getParentRoute: () => signedRoute,
  path: '/',
  component: HomePage,
})
const runSetupRoute = createRoute({
  getParentRoute: () => signedRoute,
  path: '/runs/new',
  component: RunSetupPage,
  validateSearch: (search: Record<string, unknown>): { strategy: string; version?: number } => ({
    strategy: typeof search.strategy === 'string' ? search.strategy : '',
    version: Number.isInteger(search.version) ? Number(search.version) : undefined,
  }),
})
const runResultRoute = createRoute({ getParentRoute: () => signedRoute, path: '/runs/$id', component: RunResultPage })
const pageRoutes = [
  ['/jobs', JobsPage],
  ['/strategies', StrategyListPage],
  ['/strategies/new', StrategyEditorPage],
  ['/admin/users', AdminUsersPage],
  ['/admin/rates', AdminRatesPage],
  ['/admin/holidays', AdminHolidaysPage],
  ['/admin/costs', AdminCostsPage],
] as const
const routeTree = rootRoute.addChildren([
  loginRoute,
  changePasswordRoute,
  signedRoute.addChildren([
    homeRoute,
    runSetupRoute,
    runResultRoute,
    ...pageRoutes.map(([path, component]) => createRoute({ getParentRoute: () => signedRoute, path, component })),
  ]),
])
export function createAppRouter(history?: RouterHistory) {
  return createRouter({ routeTree, history })
}
declare module '@tanstack/react-router' {
  interface Register {
    router: ReturnType<typeof createAppRouter>
  }
}
