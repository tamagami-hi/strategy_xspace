import { render, screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it } from 'vitest'
import { LongWords, beginningOf } from '../../../src/results/all/LongWords'

const CLAUSE = 'per position, the volatility at its entry less the volatility that came over its hold'
const LONG = `${CLAUSE}; ${CLAUSE}; ${CLAUSE}; ${CLAUSE}; and nothing after its last exit is read`

describe('a long explanation in a narrow cell', () => {
  it('shows a short one whole, with nothing to press', () => {
    render(<LongWords text={CLAUSE} />)
    expect(screen.getByText(CLAUSE)).toBeVisible()
    expect(screen.queryByText('Show all')).not.toBeInTheDocument()
  })

  it('shows the beginning of a long one, and the rest when pressed', async () => {
    render(<LongWords text={LONG} />)
    const rest = screen.getByText(/nothing after its last exit is read/)
    expect(rest).not.toBeVisible()
    await userEvent.click(screen.getByText('Show all'))
    expect(rest).toBeVisible()
  })

  it('cuts where a clause ends, or between two words, and loses not a letter', () => {
    const start = beginningOf(LONG)
    expect(start.endsWith(';')).toBe(true)
    expect(start.length).toBeLessThanOrEqual(240)
    expect(LONG.startsWith(start)).toBe(true)
    const plain = 'word '.repeat(100).trim()
    expect(beginningOf(plain).endsWith('word')).toBe(true)
    const { container } = render(<LongWords text={LONG} />)
    expect(container.textContent?.replace('Show all', '').replaceAll(' ', '')).toBe(LONG.replaceAll(' ', ''))
  })
})
