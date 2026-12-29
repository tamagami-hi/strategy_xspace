import { type KeyboardEvent, type ReactNode, useEffect, useId, useRef } from 'react'
import styles from '../styles/components.module.css'

function bringIntoSight(strip: HTMLElement, tab: string) {
  const held = strip.querySelector(`[data-tab="${tab}"]`)?.getBoundingClientRect()
  if (held !== undefined) {
    const { left, right } = strip.getBoundingClientRect()
    strip.scrollLeft += Math.min(0, held.left - left) || Math.max(0, held.right - right)
  }
}

export function Tabs<T extends string>({
  label,
  tabs,
  chosen,
  onChoose,
  className,
  children,
}: {
  label: string
  tabs: readonly (readonly [T, string, string?])[]
  chosen: T
  onChoose: (tab: T) => void
  className?: string
  children: ReactNode
}) {
  const id = useId()
  const list = useRef<HTMLDivElement>(null)
  const open = tabs.find(([tab]) => tab === chosen)
  useEffect(() => {
    if (list.current !== null) {
      bringIntoSight(list.current, chosen)
    }
  }, [chosen])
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
        {tabs.map(([tab, name, words]) => (
          <button
            key={tab}
            id={`${id}-${tab}`}
            type="button"
            role="tab"
            data-tab={tab}
            title={words}
            aria-selected={tab === chosen}
            aria-controls={`${id}-panel`}
            tabIndex={tab === chosen ? 0 : -1}
            onClick={() => onChoose(tab)}
          >
            {name}
          </button>
        ))}
      </div>
      <div key={chosen} id={`${id}-panel`} role="tabpanel" aria-label={open?.[2] ?? open?.[1]} tabIndex={0} className={styles.tabPanel}>
        {children}
      </div>
    </div>
  )
}
