import { render, screen } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import { PendingHeader } from '../../src/components/PendingHeader'

describe('PendingHeader', () => {
  it('titles the page while it is read and holds the rows its header will fill, hidden from assistive technology', () => {
    const { container } = render(<PendingHeader title="Reading the run…" meta actions />)
    expect(screen.getByRole('heading', { level: 1, name: 'Reading the run…' })).toBeInTheDocument()
    expect(container.querySelectorAll('[aria-hidden="true"]')).toHaveLength(2)
  })

  it('holds only the rows asked for', () => {
    const { container } = render(<PendingHeader title="Reading the analysis…" meta />)
    expect(container.querySelectorAll('[aria-hidden="true"]')).toHaveLength(1)
  })
})
