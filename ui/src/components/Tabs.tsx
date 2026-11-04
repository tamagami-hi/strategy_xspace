import type { ReactNode } from 'react'
import styles from '../styles/components.module.css'

export function Tabs<T extends string>({
  label,
  tabs,
  chosen,
  onChoose,
  children,
}: {
  label: string
  tabs: readonly (readonly [T, string])[]
  chosen: T
  onChoose: (tab: T) => void
  children: ReactNode
}) {
  const title = tabs.find(([tab]) => tab === chosen)?.[1]
  return (
    <div className={styles.tabs}>
      <div role="tablist" aria-label={label} className={styles.tabList}>
        {tabs.map(([tab, name]) => (
          <button key={tab} type="button" role="tab" aria-selected={tab === chosen} onClick={() => onChoose(tab)}>
            {name}
          </button>
        ))}
      </div>
      <div role="tabpanel" aria-label={title}>
        {children}
      </div>
    </div>
  )
}
