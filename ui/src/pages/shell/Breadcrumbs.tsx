import { useNavigate } from '@tanstack/react-router'
import type { MouseEvent, ReactNode } from 'react'
import styles from '../../styles/shell.module.css'
import type { Crumb } from './crumbs'

function plainClick(event: MouseEvent) {
  return event.button === 0 && !event.metaKey && !event.ctrlKey && !event.shiftKey && !event.altKey
}

export function HrefLink({ href, className, children }: { href: string; className?: string; children: ReactNode }) {
  const navigate = useNavigate()
  return (
    <a
      href={href}
      className={className}
      onClick={(event) => {
        if (!event.defaultPrevented && plainClick(event)) {
          event.preventDefault()
          void navigate({ href })
        }
      }}
    >
      {children}
    </a>
  )
}

export function Breadcrumbs({ trail }: { trail: readonly Crumb[] }) {
  return (
    <nav aria-label="Breadcrumb" className={styles.crumbs}>
      <ol>
        {trail.map((crumb, index) => (
          <li key={`${index}-${crumb.name}`}>
            {crumb.href ? <HrefLink href={crumb.href}>{crumb.name}</HrefLink> : <span>{crumb.name}</span>}
          </li>
        ))}
      </ol>
    </nav>
  )
}
