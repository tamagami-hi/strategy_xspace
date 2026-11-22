import { render, screen } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import { Reserved } from '../../src/components/Reserved'

describe('Reserved', () => {
  it('keeps the place of controls it may not show yet, out of reach, and shows them in the same place', () => {
    const { rerender } = render(
      <Reserved until>
        <button type="button">Adjust</button>
      </Reserved>,
    )
    expect(screen.queryByRole('button', { name: 'Adjust' })).not.toBeInTheDocument()
    const held = screen.getByRole('button', { name: 'Adjust', hidden: true })
    expect(held.closest('[inert]')).not.toBeNull()
    rerender(
      <Reserved until={false}>
        <button type="button">Adjust</button>
      </Reserved>,
    )
    expect(screen.getByRole('button', { name: 'Adjust' })).toBe(held)
    expect(held.closest('[inert]')).toBeNull()
  })
})
