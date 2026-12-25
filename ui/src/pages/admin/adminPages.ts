import { AdminAuditPage } from './AdminAuditPage'
import { AdminClaudePage } from './AdminClaudePage'
import { AdminChargesPage, AdminFreezesPage, AdminLotsPage, AdminPlansPage, AdminSessionsPage } from './AdminCostsPage'
import { AdminEventsPage } from './AdminEventsPage'
import { AdminHolidaysPage } from './AdminHolidaysPage'
import { AdminJobsPage } from './AdminJobsPage'
import { AdminLotDaysPage } from './AdminLotDaysPage'
import { AdminMarketPage } from './AdminMarketPage'
import { AdminRatesPage } from './AdminRatesPage'
import { AdminSettingsPage } from './AdminSettingsPage'
import { AdminSpecialSessionsPage } from './AdminSpecialSessionsPage'
import { AdminStockSplitsRoute } from './AdminStockSplitsPage'
import { AdminStoragePage } from './AdminStoragePage'
import { AdminUsagePage } from './AdminUsagePage'
import { AdminUsersPage } from './AdminUsersPage'
import { ServiceHealth } from '../shell/ServiceHealth'

export const ADMIN_GROUPS = [
  {
    id: 'people',
    name: 'People',
    pages: [
      ['/admin/users', 'Users', AdminUsersPage],
      ['/admin/usage', 'Usage', AdminUsagePage],
      ['/admin/audit', 'Audit', AdminAuditPage],
    ],
  },
  {
    id: 'market-data',
    name: 'Market data',
    pages: [
      ['/admin/market', 'Archive and scans', AdminMarketPage],
      ['/admin/lot-days', 'Lots by day', AdminLotDaysPage],
      ['/admin/storage', 'Store', AdminStoragePage],
      ['/admin/holidays', 'Holidays', AdminHolidaysPage],
      ['/admin/special-sessions', 'Special sessions', AdminSpecialSessionsPage],
      ['/admin/events', 'Events', AdminEventsPage],
    ],
  },
  {
    id: 'costs-and-rates',
    name: 'Costs and rates',
    pages: [
      ['/admin/costs', 'Lot sizes', AdminLotsPage],
      ['/admin/costs/splits', 'Splits, bonuses and rights', AdminStockSplitsRoute],
      ['/admin/costs/charges', 'Charges', AdminChargesPage],
      ['/admin/costs/sessions', 'Sessions', AdminSessionsPage],
      ['/admin/costs/plans', 'Brokerage plans', AdminPlansPage],
      ['/admin/costs/freezes', 'Freeze quantities', AdminFreezesPage],
      ['/admin/rates', 'Repo rate', AdminRatesPage],
    ],
  },
  {
    id: 'system',
    name: 'System',
    pages: [
      ['/admin/jobs', 'All jobs', AdminJobsPage],
      ['/admin/settings', 'Settings', AdminSettingsPage],
      ['/admin/claude', 'Claude connections', AdminClaudePage],
      ['/admin/health', 'Service health', ServiceHealth],
    ],
  },
] as const

export type AdminGroup = (typeof ADMIN_GROUPS)[number]

export type AdminPath = AdminGroup['pages'][number][0]

export function adminPageAt(pathname: string): { group: AdminGroup; path: AdminPath; name: string } {
  const trimmed = pathname.length > 1 ? pathname.replace(/\/+$/, '') : pathname
  for (const group of ADMIN_GROUPS) {
    const page = group.pages.find(([path]) => path === trimmed)
    if (page) {
      return { group, path: page[0], name: page[1] }
    }
  }
  const [path, name] = ADMIN_GROUPS[0].pages[0]
  return { group: ADMIN_GROUPS[0], path, name }
}
