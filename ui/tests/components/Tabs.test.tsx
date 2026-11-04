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
