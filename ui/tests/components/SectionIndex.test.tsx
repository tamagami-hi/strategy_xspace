import { act, render, screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { type IndexEntry, SectionIndex } from '../../src/components/SectionIndex'

const ENTRIES: IndexEntry[] = [
  { id: 'one', title: 'Basics', mark: 'done' },
  { id: 'two', title: 'Timing', mark: 'wrong' },
  { id: 'three', title: 'Filters', mark: 'warned' },
  { id: 'four', title: 'Parameters', mark: 'unset' },
]

type Seen = (entries: { target: Element; isIntersecting: boolean }[]) => void

function page(entries: IndexEntry[] = ENTRIES) {
  return render(
    <>
      <SectionIndex label="Sections" entries={entries} />
      {entries.map((entry) => (
        <section key={entry.id} id={entry.id} tabIndex={-1} aria-label={entry.title} />
      ))}
    </>,
  )
}

function observed() {
  const watched: Element[] = []
  let report: Seen = () => {}
  vi.stubGlobal(
    'IntersectionObserver',
    class {
      constructor(callback: Seen) {
        report = callback
      }
      observe(target: Element) {
        watched.push(target)
      }
      disconnect() {}
    },
  )
  return { watched, report: (...seen: Parameters<Seen>) => act(() => report(...seen)) }
}

afterEach(() => {
  vi.unstubAllGlobals()
  vi.restoreAllMocks()
})

describe('the section index', () => {
  it('names each section with its mark, and marks the first as current', () => {
    page()
    const index = screen.getByRole('navigation', { name: 'Sections' })
    expect(index).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Basics, done' })).toHaveAttribute('aria-current', 'location')
    expect(screen.getByRole('button', { name: 'Timing, has a problem' })).not.toHaveAttribute('aria-current')
    expect(screen.getByRole('button', { name: 'Filters, has a warning' })).toHaveAttribute('data-mark', 'warned')
    expect(screen.getByRole('button', { name: 'Parameters, nothing set' })).toBeInTheDocument()
  })

  it('names a section with no mark by its title alone', () => {
    page([{ id: 'one', title: 'The range' }])
    expect(screen.getByRole('button', { name: 'The range' })).not.toHaveAttribute('data-mark')
  })

  it('jumps to a section: scrolls it to the top, focuses it and marks it current', async () => {
    const scrolled = vi.fn()
    Element.prototype.scrollIntoView = scrolled
    page()
    await userEvent.click(screen.getByRole('button', { name: 'Filters, has a warning' }))
    expect(scrolled).toHaveBeenCalledWith({ behavior: 'smooth', block: 'start' })
    expect(scrolled.mock.contexts[0]).toBe(screen.getByRole('region', { name: 'Filters' }))
    expect(screen.getByRole('region', { name: 'Filters' })).toHaveFocus()
    expect(screen.getByRole('button', { name: 'Filters, has a warning' })).toHaveAttribute('aria-current', 'location')
    expect(screen.getByRole('button', { name: 'Basics, done' })).not.toHaveAttribute('aria-current')
  })

  it('jumps without the smooth scroll when motion is reduced', async () => {
    const scrolled = vi.fn()
    Element.prototype.scrollIntoView = scrolled
    vi.stubGlobal('matchMedia', (query: string) => ({ matches: query === '(prefers-reduced-motion: reduce)' }))
    page()
    await userEvent.click(screen.getByRole('button', { name: 'Timing, has a problem' }))
    expect(scrolled).toHaveBeenCalledWith({ behavior: 'auto', block: 'start' })
  })

  it('marks the topmost section in view as the page scrolls', () => {
    const { watched, report } = observed()
    page()
    expect(watched.map((each) => each.id)).toEqual(['one', 'two', 'three', 'four'])
    const [one, two, three] = watched
    report([
      { target: two, isIntersecting: true },
      { target: three, isIntersecting: true },
    ])
    expect(screen.getByRole('button', { name: 'Timing, has a problem' })).toHaveAttribute('aria-current', 'location')
    report([
      { target: two, isIntersecting: false },
      { target: one, isIntersecting: false },
    ])
    expect(screen.getByRole('button', { name: 'Filters, has a warning' })).toHaveAttribute('aria-current', 'location')
  })

  it('keeps a jumped-to section current until the reader scrolls', async () => {
    Element.prototype.scrollIntoView = vi.fn()
    const { watched, report } = observed()
    page()
    await userEvent.click(screen.getByRole('button', { name: 'Parameters, nothing set' }))
    report([{ target: watched[2], isIntersecting: true }])
    expect(screen.getByRole('button', { name: 'Parameters, nothing set' })).toHaveAttribute('aria-current', 'location')
    act(() => {
      window.dispatchEvent(new Event('wheel'))
    })
    report([{ target: watched[2], isIntersecting: true }])
    expect(screen.getByRole('button', { name: 'Filters, has a warning' })).toHaveAttribute('aria-current', 'location')
  })
})
