import { render, screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'
import { PaneGuard } from '../../../src/replay/charts/PaneGuard'

const failing = { now: true }

function Chart() {
  if (failing.now) {
    throw new Error('Cannot update oldest data')
  }
  return <p>the chart</p>
}

describe('a chart that fails', () => {
  it('says so in its own place, keeps the rest of the page, and can be drawn again', async () => {
    vi.spyOn(console, 'error').mockImplementation(() => undefined)
    failing.now = true
    render(
      <>
        <PaneGuard name="2" reset="1m">
          <Chart />
        </PaneGuard>
        <p>the other charts</p>
      </>,
    )
    const region = screen.getByRole('region', { name: 'Chart 2' })
    expect(region).toHaveTextContent('Chart 2 could not be drawn: Cannot update oldest data')
    expect(screen.getByText('the other charts')).toBeInTheDocument()
    failing.now = false
    await userEvent.click(screen.getByRole('button', { name: 'Draw it again' }))
    expect(screen.getByText('the chart')).toBeInTheDocument()
  })

  it('draws again by itself when its chart is changed', () => {
    vi.spyOn(console, 'error').mockImplementation(() => undefined)
    failing.now = true
    const { rerender } = render(
      <PaneGuard name="1" reset="1m">
        <Chart />
      </PaneGuard>,
    )
    expect(screen.getByRole('region', { name: 'Chart 1' })).toHaveTextContent('could not be drawn')
    failing.now = false
    rerender(
      <PaneGuard name="1" reset="5m">
        <Chart />
      </PaneGuard>,
    )
    expect(screen.getByText('the chart')).toBeInTheDocument()
  })
})
