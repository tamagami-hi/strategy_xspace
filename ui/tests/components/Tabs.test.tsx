import { render, screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { useState } from 'react'
import { describe, expect, it } from 'vitest'
import { Tabs } from '../../src/components/Tabs'

const NAMES = [
  ['summary', 'Summary'],
  ['trades', 'Trades'],
] as const

function Host() {
  const [tab, setTab] = useState<(typeof NAMES)[number][0]>('summary')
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
