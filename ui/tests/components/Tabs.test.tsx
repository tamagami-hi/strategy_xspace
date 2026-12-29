import { render, screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { useState } from 'react'
import { describe, expect, it, vi } from 'vitest'
import { Tabs } from '../../src/components/Tabs'

const NAMES = [
  ['summary', 'Summary'],
  ['trades', 'Trades'],
] as const

type Name = (typeof NAMES)[number][0]

function Host() {
  const [tab, setTab] = useState<Name>('summary')
  return (
    <Tabs label="Result" tabs={NAMES} chosen={tab} onChoose={setTab}>
      <p>showing {tab}</p>
    </Tabs>
  )
}

describe('Tabs', () => {
  it('marks the chosen tab and shows its panel', async () => {
    render(<Host />)
    expect(screen.getByRole('tab', { name: 'Summary' })).toHaveAttribute('aria-selected', 'true')
    await userEvent.click(screen.getByRole('tab', { name: 'Trades' }))
    expect(screen.getByRole('tab', { name: 'Trades' })).toHaveAttribute('aria-selected', 'true')
    expect(screen.getByRole('tabpanel', { name: 'Trades' })).toHaveTextContent('showing trades')
  })
})

describe('Tabs that do not all fit in their row', () => {
  it('scroll the chosen one into sight, just as far as it needs, and stand still for one that is', () => {
    const at = (left: number, right: number) => ({ left, right }) as DOMRect
    const places: Record<string, DOMRect> = { summary: at(-30, 60), trades: at(60, 150) }
    const asked = vi.spyOn(HTMLElement.prototype, 'getBoundingClientRect').mockImplementation(function (this: HTMLElement) {
      return places[this.dataset.tab ?? ''] ?? at(0, 100)
    })
    const view = (chosen: Name) => (
      <Tabs label="Result" tabs={NAMES} chosen={chosen} onChoose={() => undefined}>
        shown
      </Tabs>
    )
    const { rerender } = render(view('trades'))
    const strip = screen.getByRole('tablist')
    expect(strip.scrollLeft).toBe(50)
    rerender(view('summary'))
    expect(strip.scrollLeft).toBe(20)
    places.trades = at(10, 90)
    rerender(view('trades'))
    expect(strip.scrollLeft).toBe(20)
    asked.mockRestore()
  })
})

describe('Tabs, by the keyboard', () => {
  it('moves between the tabs with the arrows, Home and End, keeping one in the tab order', async () => {
    render(<Host />)
    const summary = screen.getByRole('tab', { name: 'Summary' })
    expect(summary).toHaveAttribute('tabindex', '0')
    expect(screen.getByRole('tab', { name: 'Trades' })).toHaveAttribute('tabindex', '-1')
    summary.focus()
    await userEvent.keyboard('{ArrowRight}')
    expect(screen.getByRole('tab', { name: 'Trades' })).toHaveFocus()
    expect(screen.getByRole('tabpanel', { name: 'Trades' })).toHaveTextContent('showing trades')
    await userEvent.keyboard('{ArrowRight}')
    expect(summary).toHaveFocus()
    await userEvent.keyboard('{End}')
    expect(screen.getByRole('tab', { name: 'Trades' })).toHaveAttribute('aria-selected', 'true')
    await userEvent.keyboard('{Home}')
    expect(summary).toHaveAttribute('aria-selected', 'true')
    await userEvent.keyboard('{ArrowLeft}')
    expect(screen.getByRole('tab', { name: 'Trades' })).toHaveFocus()
    expect(screen.getByRole('tab', { name: 'Trades' })).toHaveAttribute(
      'aria-controls',
      screen.getByRole('tabpanel').id,
    )
  })
})
