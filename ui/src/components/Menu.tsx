import { type KeyboardEvent, type ReactNode, useEffect, useId, useRef, useState } from 'react'
import { createPortal } from 'react-dom'
import styles from '../styles/overlays.module.css'
import { useMenuPlace } from './useMenuPlace'

export interface MenuItem {
  key?: string
  label: string
  onSelect: () => void
  danger?: boolean
  disabled?: boolean
  checked?: boolean
  detail?: string
}

function moveFocus(items: HTMLElement[], from: number, step: number) {
  if (items.length === 0) {
    return
  }
  items[(from + step + items.length) % items.length].focus()
}

export function Menu({
  label,
  button,
  items,
  align = 'end',
  variant = 'ghost',
  wide = false,
  listLabel = label,
  onOpen,
}: {
  label: string
  button: ReactNode
  items: readonly MenuItem[]
  align?: 'start' | 'end'
  variant?: 'ghost' | 'secondary'
  wide?: boolean
  listLabel?: string
  onOpen?: () => void
}) {
  const [open, setOpen] = useState(false)
  const id = useId()
  const trigger = useRef<HTMLButtonElement>(null)
  const list = useRef<HTMLDivElement>(null)
  useMenuPlace(trigger, list, open, align)

  function entries() {
    return [
      ...(list.current?.querySelectorAll<HTMLElement>(
        '[role="menuitem"]:not([aria-disabled="true"]), [role="menuitemradio"]',
      ) ?? []),
    ]
  }

  useEffect(() => {
    if (!open) {
      return
    }
    entries()[0]?.focus({ preventScroll: true })
    function outside(event: MouseEvent) {
      const target = event.target as Node
      if (!list.current?.contains(target) && !trigger.current?.contains(target)) {
        setOpen(false)
      }
    }
    document.addEventListener('mousedown', outside)
    return () => document.removeEventListener('mousedown', outside)
  }, [open])

  function close() {
    setOpen(false)
    trigger.current?.focus()
  }

  function onTriggerKey(event: KeyboardEvent<HTMLButtonElement>) {
    if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
      event.preventDefault()
      setOpen(true)
    }
  }

  function onListKey(event: KeyboardEvent<HTMLDivElement>) {
    const all = entries()
    const at = all.indexOf(document.activeElement as HTMLElement)
    if (event.key === 'ArrowDown') {
      event.preventDefault()
      moveFocus(all, at, 1)
    } else if (event.key === 'ArrowUp') {
      event.preventDefault()
      moveFocus(all, at, -1)
    } else if (event.key === 'Home') {
      event.preventDefault()
      all[0]?.focus()
    } else if (event.key === 'End') {
      event.preventDefault()
      all[all.length - 1]?.focus()
    } else if (event.key === 'Escape') {
      event.preventDefault()
      close()
    } else if (event.key === 'Tab') {
      close()
    }
  }

  return (
    <div className={styles.menu}>
      <button
        ref={trigger}
        type="button"
        data-variant={variant === 'ghost' ? 'ghost' : undefined}
        aria-label={label}
        aria-haspopup="menu"
        aria-expanded={open}
        aria-controls={open ? id : undefined}
        onClick={() => {
          if (!open) {
            onOpen?.()
          }
          setOpen(!open)
        }}
        onKeyDown={onTriggerKey}
      >
        {button}
      </button>
      {open &&
        createPortal(
          <div
            ref={list}
            id={id}
            role="menu"
            aria-label={listLabel}
            className={styles.menuList}
            data-wide={wide || undefined}
            onKeyDown={onListKey}
          >
            {items.map((item, index) => (
              <button
                key={item.key ?? item.label}
                type="button"
                role={item.checked === undefined ? 'menuitem' : 'menuitemradio'}
                aria-checked={item.checked}
                aria-labelledby={item.detail ? `${id}-${index}-label` : undefined}
                aria-describedby={item.detail ? `${id}-${index}` : undefined}
                tabIndex={-1}
                aria-disabled={item.disabled || undefined}
                data-danger={item.danger || undefined}
                onClick={() => {
                  if (item.disabled) {
                    return
                  }
                  close()
                  item.onSelect()
                }}
              >
                <span id={`${id}-${index}-label`}>{item.label}</span>
                {item.detail && (
                  <span id={`${id}-${index}`} className={styles.menuDetail}>
                    {item.detail}
                  </span>
                )}
              </button>
            ))}
          </div>,
          document.body,
        )}
    </div>
  )
}
