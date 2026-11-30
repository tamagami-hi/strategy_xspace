import { type RefObject, useEffect, useRef, useState } from 'react'
import styles from '../styles/sectionIndex.module.css'

export type SectionMark = 'done' | 'warned' | 'wrong' | 'unset'

export interface IndexEntry {
  id: string
  title: string
  mark?: SectionMark
}

const MARK_WORDS: Record<SectionMark, string> = {
  done: 'done',
  warned: 'has a warning',
  wrong: 'has a problem',
  unset: 'nothing set',
}

const MARK_SIGNS: Record<SectionMark, string> = { done: '✓', warned: '!', wrong: '×', unset: '' }

const READING_BAND = '0% 0% -65% 0%'
const READER_SCROLLS = ['wheel', 'touchmove', 'keydown'] as const

function useSectionInView(ids: readonly string[], pinned: RefObject<boolean>, onView: (id: string) => void) {
  const joined = ids.join(' ')
  const latest = useRef(onView)
  useEffect(() => {
    latest.current = onView
  })
  useEffect(() => {
    if (typeof IntersectionObserver === 'undefined') {
      return undefined
    }
    const order = joined.split(' ')
    const seen = new Set<string>()
    const observer = new IntersectionObserver(
      (entries) => {
        for (const entry of entries) {
          if (entry.isIntersecting) {
            seen.add(entry.target.id)
          } else {
            seen.delete(entry.target.id)
          }
        }
        const first = order.find((id) => seen.has(id))
        if (!pinned.current && first !== undefined) {
          latest.current(first)
        }
      },
      { rootMargin: READING_BAND },
    )
    for (const id of order) {
      const target = document.getElementById(id)
      if (target) {
        observer.observe(target)
      }
    }
    return () => observer.disconnect()
  }, [joined, pinned])
}

function useReaderScrolls(pinned: RefObject<boolean>) {
  useEffect(() => {
    const release = () => {
      pinned.current = false
    }
    for (const event of READER_SCROLLS) {
      window.addEventListener(event, release, { passive: true })
    }
    return () => {
      for (const event of READER_SCROLLS) {
        window.removeEventListener(event, release)
      }
    }
  }, [pinned])
}

export function scrollBehaviour(): ScrollBehavior {
  return window.matchMedia?.('(prefers-reduced-motion: reduce)').matches ? 'auto' : 'smooth'
}

export function SectionIndex({ label, entries }: { label: string; entries: readonly IndexEntry[] }) {
  const [current, setCurrent] = useState<string | null>(null)
  const pinned = useRef(false)
  const ids = entries.map((entry) => entry.id)
  useSectionInView(ids, pinned, setCurrent)
  useReaderScrolls(pinned)
  const shown = current !== null && ids.includes(current) ? current : ids[0]
  const jump = (id: string) => {
    const target = document.getElementById(id)
    if (!target) {
      return
    }
    pinned.current = true
    setCurrent(id)
    target.scrollIntoView?.({ behavior: scrollBehaviour(), block: 'start' })
    target.focus({ preventScroll: true })
  }
  return (
    <nav aria-label={label} className={styles.index}>
      <ol>
        {entries.map((entry) => (
          <li key={entry.id}>
            <button
              type="button"
              aria-label={entry.mark ? `${entry.title}, ${MARK_WORDS[entry.mark]}` : undefined}
              aria-current={entry.id === shown ? 'location' : undefined}
              data-mark={entry.mark}
              onClick={() => jump(entry.id)}
            >
              {entry.mark && (
                <span className={styles.mark} aria-hidden="true">
                  {MARK_SIGNS[entry.mark]}
                </span>
              )}
              <span className={styles.title}>{entry.title}</span>
            </button>
          </li>
        ))}
      </ol>
    </nav>
  )
}
