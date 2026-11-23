import { Outlet, useLocation, useNavigate } from '@tanstack/react-router'
import { Tabs } from '../../components/Tabs'
import styles from '../../styles/admin.module.css'
import { PageHeader } from '../shell/PageHeader'
import { type AdminPath, adminPageAt } from './adminPages'

export function AdminGroupPage() {
  const { pathname } = useLocation()
  const navigate = useNavigate()
  const { group, path } = adminPageAt(pathname)
  const tabs = group.pages.map(([to, name]): readonly [AdminPath, string] => [to, name])
  const title = tabs.find(([to]) => to === path)?.[1] ?? group.name
  return (
    <div className={styles.group}>
      <PageHeader title={title} />
      <Tabs label={group.name} tabs={tabs} chosen={path} onChoose={(to) => void navigate({ to })}>
        <Outlet />
      </Tabs>
    </div>
  )
}
