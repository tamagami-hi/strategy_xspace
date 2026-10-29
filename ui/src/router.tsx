import { type RouterHistory, createRootRoute, createRoute, createRouter } from '@tanstack/react-router'
import { HomePage } from './pages/home/HomePage'
import { AppShell } from './pages/shell/AppShell'

const rootRoute = createRootRoute({ component: AppShell })

const homeRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/',
  component: HomePage,
})

const routeTree = rootRoute.addChildren([homeRoute])

export function createAppRouter(history?: RouterHistory) {
  return createRouter({ routeTree, history })
}

declare module '@tanstack/react-router' {
  interface Register {
    router: ReturnType<typeof createAppRouter>
  }
}
