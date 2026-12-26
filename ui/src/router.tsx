import { type RouterHistory, createRootRoute, createRoute, createRouter, lazyRouteComponent } from '@tanstack/react-router'
import { AdminGroupPage } from './pages/admin/AdminGroupPage'
import { AdminUserWorkPage } from './pages/admin/AdminUserWorkPage'
import { ADMIN_GROUPS } from './pages/admin/adminPages'
import { AnalysisListPage } from './pages/analyses/AnalysisListPage'
import { AnalysisPage } from './pages/analyses/AnalysisPage'
import { ComparePage } from './pages/compare/ComparePage'
import { HomePage } from './pages/home/HomePage'
import { JobsPage } from './pages/jobs/JobsPage'
import { ChangePasswordPage } from './pages/login/ChangePasswordPage'
import { LoginPage } from './pages/login/LoginPage'
import { ReplayPage } from './pages/replay/ReplayPage'
import { RunListPage } from './pages/runs/RunListPage'
import { RunResultPage } from './pages/runs/RunResultPage'
import { RunSetupPage } from './pages/runs/RunSetupPage'
import { SharePage } from './pages/share/SharePage'
import { SharedWithMePage } from './pages/shared/SharedWithMePage'
import { SimulatorPage } from './pages/simulator/SimulatorPage'
import { AppShell } from './pages/shell/AppShell'
import { RequireAdmin } from './pages/shell/RequireAdmin'
import { RequireSession } from './pages/shell/RequireSession'
import { StrategyEditorPage } from './pages/strategies/StrategyEditorPage'
import { StrategyListPage } from './pages/strategies/StrategyListPage'
import { StrategyPage } from './pages/strategies/StrategyPage'
import { SweepResultPage } from './pages/sweeps/SweepResultPage'
import { SweepListPage } from './pages/sweeps/SweepListPage'
import { SweepSetupPage } from './pages/sweeps/SweepSetupPage'
import { WhatIfPage } from './pages/whatif/WhatIfPage'
import { readAddress } from './whatif/address'
const rootRoute = createRootRoute({ component: AppShell })
const loginRoute = createRoute({ getParentRoute: () => rootRoute, path: '/login', component: LoginPage })
const changePasswordRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/change-password',
  component: ChangePasswordPage,
})
const docsRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/docs',
  component: lazyRouteComponent(() => import('./pages/docs/DocsPage'), 'DocsPage'),
})
const signedRoute = createRoute({ getParentRoute: () => rootRoute, id: 'signed', component: RequireSession })
const homeRoute = createRoute({
  getParentRoute: () => signedRoute,
  path: '/',
  component: HomePage,
})
function textOf(value: unknown) {
  return typeof value === 'string' ? value : undefined
}
function strategySearch(search: Record<string, unknown>): { strategy: string; version?: number } {
  return {
    strategy: textOf(search.strategy) ?? '',
    version: Number.isInteger(search.version) ? Number(search.version) : undefined,
  }
}
const runSetupRoute = createRoute({
  getParentRoute: () => signedRoute,
  path: '/runs/new',
  component: RunSetupPage,
  validateSearch: strategySearch,
})
const sweepSetupRoute = createRoute({
  getParentRoute: () => signedRoute,
  path: '/sweeps/new',
  component: SweepSetupPage,
  validateSearch: strategySearch,
})
const compareRoute = createRoute({
  getParentRoute: () => signedRoute,
  path: '/compare',
  component: ComparePage,
  validateSearch: (search: Record<string, unknown>): { runs?: string } => ({ runs: textOf(search.runs) }),
})
const replayRoute = createRoute({
  getParentRoute: () => signedRoute,
  path: '/replay',
  component: ReplayPage,
  validateSearch: (search: Record<string, unknown>): { date?: string; underlying?: string; run?: string; source?: string } => ({
    date: textOf(search.date),
    underlying: textOf(search.underlying),
    run: textOf(search.run),
    source: textOf(search.source),
  }),
})
const simulatorRoute = createRoute({
  getParentRoute: () => signedRoute,
  path: '/simulator',
  component: SimulatorPage,
  validateSearch: (search: Record<string, unknown>): { date?: string; underlying?: string } => ({
    date: textOf(search.date),
    underlying: textOf(search.underlying),
  }),
})
const whatIfRoute = createRoute({
  getParentRoute: () => signedRoute,
  path: '/what-if',
  component: WhatIfPage,
  validateSearch: readAddress,
})
const runResultRoute = createRoute({ getParentRoute: () => signedRoute, path: '/runs/$id', component: RunResultPage })
const strategyRoute = createRoute({ getParentRoute: () => signedRoute, path: '/strategies/$id', component: StrategyPage })
const strategyVersionRoute = createRoute({
  getParentRoute: () => signedRoute,
  path: '/strategies/$id/v/$version',
  component: StrategyPage,
})
const sweepResultRoute = createRoute({ getParentRoute: () => signedRoute, path: '/sweeps/$id', component: SweepResultPage })
const analysisRoute = createRoute({ getParentRoute: () => signedRoute, path: '/analyses/$id', component: AnalysisPage })
const adminRoute = createRoute({ getParentRoute: () => signedRoute, id: 'admin', component: RequireAdmin })
const adminUserWorkRoute = createRoute({
  getParentRoute: () => adminRoute,
  path: '/admin/users/$id',
  component: AdminUserWorkPage,
})
const pageRoutes = [
  ['/analyses', AnalysisListPage],
  ['/jobs', JobsPage],
  ['/runs', RunListPage],
  ['/shared', SharedWithMePage],
  ['/share', SharePage],
  ['/sweeps', SweepListPage],
  ['/strategies', StrategyListPage],
  ['/strategies/new', StrategyEditorPage],
] as const
const adminGroupRoutes = ADMIN_GROUPS.map(({ id, pages }) => {
  const group = createRoute({ getParentRoute: () => adminRoute, id, component: AdminGroupPage })
  return group.addChildren(pages.map(([path, , component]) => createRoute({ getParentRoute: () => group, path, component })))
})
const routeTree = rootRoute.addChildren([
  loginRoute,
  changePasswordRoute,
  docsRoute,
  signedRoute.addChildren([
    homeRoute,
    runSetupRoute,
    sweepSetupRoute,
    compareRoute,
    replayRoute,
    simulatorRoute,
    whatIfRoute,
    runResultRoute,
    strategyRoute,
    strategyVersionRoute,
    sweepResultRoute,
    analysisRoute,
    ...pageRoutes.map(([path, component]) => createRoute({ getParentRoute: () => signedRoute, path, component })),
    adminRoute.addChildren([adminUserWorkRoute, ...adminGroupRoutes]),
  ]),
])
export function createAppRouter(history?: RouterHistory) {
  return createRouter({
    routeTree,
    history,
    scrollRestoration: true,
    getScrollRestorationKey: (location) => location.href,
  })
}
declare module '@tanstack/react-router' {
  interface Register {
    router: ReturnType<typeof createAppRouter>
  }
}
