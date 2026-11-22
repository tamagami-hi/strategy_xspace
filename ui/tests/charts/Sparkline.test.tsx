import { render, screen } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import { Sparkline } from '../../src/charts/Sparkline'

describe('Sparkline', () => {
  it('keeps its box, out of the reading order, until it has two known values', () => {
    const { container, rerender } = render(<Sparkline label="Equity of run r1" values={[null, 5]} />)
    expect(screen.queryByRole('img')).not.toBeInTheDocument()
    expect(container.firstElementChild).toHaveAttribute('aria-hidden', 'true')
    rerender(<Sparkline label="Equity of run r1" values={[1, 5]} />)
    expect(screen.getByRole('img', { name: 'Equity of run r1' })).toBeInTheDocument()
  })
})
