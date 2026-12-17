import { type KeyboardEvent, type ReactNode, useId, useRef } from 'react'
import styles from '../styles/components.module.css'

export function Tabs<T extends string>({
  label,
  tabs,
  chosen,
  onChoose,
  className,
  children,
}: {
  label: string
  tabs: readonly (readonly [T, string])[]
  chosen: T
  onChoose: (tab: T) => void
  className?: string
  children: ReactNode
}) {
  const id = useId()
  const list = useRef<HTMLDivElement>(null)
  const title = tabs.find(([tab]) => tab === chosen)?.[1]
  function go(index: number) {
    const [tab] = tabs[(index + tabs.length) % tabs.length]
    onChoose(tab)
    list.current?.querySelector<HTMLElement>(`[data-tab="${tab}"]`)?.focus()
  }
  function onKey(event: KeyboardEvent<HTMLDivElement>) {
    const at = tabs.findIndex(([tab]) => tab === chosen)
    const moves: Record<string, number> = { ArrowRight: at + 1, ArrowLeft: at - 1, Home: 0, End: tabs.length - 1 }
    if (event.key in moves) {
      event.preventDefault()
      go(moves[event.key])
    }
  }
  return (
    <div className={className ? `${styles.tabs} ${className}` : styles.tabs}>
      <div ref={list} role="tablist" aria-label={label} className={styles.tabList} onKeyDown={onKey}>
        {tabs.map(([tab, name]) => (
          <button
            key={tab}
            id={`${id}-${tab}`}
            type="button"
            role="tab"
            data-tab={tab}
            aria-selected={tab === chosen}
            aria-controls={`${id}-panel`}
            tabIndex={tab === chosen ? 0 : -1}
            onClick={() => onChoose(tab)}
          >
            {name}
          </button>
        ))}
      </div>
      <div key={chosen} id={`${id}-panel`} role="tabpanel" aria-label={title} tabIndex={0} className={styles.tabPanel}>
        {children}
      </div>
    </div>
  )
}
