import { render, screen } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import { Terms } from '../../src/whatif/Terms'
import { TERMS } from '../../src/whatif/terms'

const TABS = ['charts', 'lines', 'chain', 'why', 'time', 'turns', 'basis']

const named = () => screen.queryAllByRole('term').map((each) => each.textContent)

describe('what the words mean', () => {
  it('is closed at first, and there for every tab', () => {
    expect(Object.keys(TERMS)).toEqual(TABS)
    for (const tab of TABS) {
      const view = render(<Terms tab={tab} />)
      expect(screen.getByRole('group')).not.toHaveAttribute('open')
      expect(screen.getByText('What the words mean')).toBeVisible()
      expect(named().length).toBeGreaterThan(0)
      view.unmount()
    }
  })

  it('names only the words the tab uses', () => {
    render(<Terms tab="chain" />)
    expect(named()).toEqual(['Paths', 'ATM', 'Settlement', 'IV', 'Spread'])
  })

  it('says that an option right at its strike can settle a little otherwise than on a path', () => {
    render(<Terms tab="charts" />)
    expect(screen.getByText(/^What an option is paid by when it expires: .* can be paid a few rupees more or less than a path says\.$/)).toBeInTheDocument()
  })

  it('says of the band how many paths lie between its lines', () => {
    render(<Terms tab="charts" />)
    expect(screen.getByText('The two outer thin lines. At any minute 98 of 100 paths lie between them.')).toBeInTheDocument()
  })

  it('means the same word the same way in every tab', () => {
    const meanings = new Map(Object.values(TERMS).flat())
    expect(Object.values(TERMS).flat().every(([term, meaning]) => meanings.get(term) === meaning)).toBe(true)
  })
})
