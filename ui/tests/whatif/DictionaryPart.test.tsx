import { render, screen, within } from '@testing-library/react'
import { beforeEach, describe, expect, it } from 'vitest'
import { PARTS } from '../../src/pages/whatif/parts'
import { DictionaryPart } from '../../src/whatif/DictionaryPart'

const TABS = ['Charts', ...PARTS.map(({ title }) => title)]

function wordsOf(tab: string) {
  return within(screen.getByRole('region', { name: tab }))
    .getAllByRole('term')
    .map((each) => each.textContent)
}

describe('the dictionary', () => {
  beforeEach(() => {
    render(<DictionaryPart />)
  })

  it('lies open, with every word once, under the name of the first tab that uses it, in the order of the tabs', () => {
    const headings = screen.getAllByRole('heading', { level: 3 }).map((each) => each.textContent ?? '')
    expect(headings).toEqual(['Charts', 'Lines', 'Chain', 'Why', 'Time', 'Turns'])
    expect(headings).toEqual(TABS.filter((tab) => headings.includes(tab)))
    expect(document.querySelector('details')).toBeNull()
    const words = screen.getAllByRole('term').map((each) => each.textContent)
    expect(new Set(words).size).toBe(words.length)
    expect(screen.getAllByRole('definition').every((each) => each.textContent !== '')).toBe(true)
  })

  it('leaves out no word', () => {
    expect(wordsOf('Charts')).toEqual(
      ['Paths', 'Last candle', 'Cloud', 'Band', 'Middle', 'Normal', 'Upper extreme / Lower extreme', 'Closest paths', 'ATM', 'Straddle', 'Settlement', 'IV', 'India VIX', 'Pivot, R1 to R3, S1 to S3'],
    )
    expect(wordsOf('Why')).toEqual(['Smile', 'Delta', 'Gamma', 'Vega', 'Theta'])
    expect(['Lines', 'Chain', 'Time', 'Turns'].flatMap(wordsOf)).toEqual(['Average gap', 'Spread', 'Time value', 'Turn'])
  })

  it('says that an option right at its strike can settle a little otherwise than on a path', () => {
    expect(screen.getByText(/^What an option is paid by when it expires: .* can be paid a few rupees more or less than a path says\.$/)).toBeInTheDocument()
  })

  it('says of the band how many paths lie between its lines', () => {
    expect(screen.getByText('The two outer thin lines. At any minute 98 of 100 paths lie between them.')).toBeInTheDocument()
  })
})
