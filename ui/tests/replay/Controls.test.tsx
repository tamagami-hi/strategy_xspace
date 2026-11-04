import { fireEvent, render, screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'
import { Controls } from '../../src/replay/Controls'
import { GAP_FROM, GRID, SECOND, T0 } from './fixtures'

function setup(overrides = {}) {
  const props = {
    grid: GRID,
    ts: T0,
    playing: false,
    speed: 1 as const,
    onPlay: vi.fn(),
    onPause: vi.fn(),
    onStep: vi.fn(),
    onSpeed: vi.fn(),
    onSeek: vi.fn(),
    ...overrides,
  }
  render(<Controls {...props} />)
  return props
}

describe('Controls', () => {
  it('offers exactly the six speeds and shows the one in force', async () => {
    const { onSpeed } = setup({ speed: 10 })
    const group = within(screen.getByRole('group', { name: 'Speed' }))
    expect(group.getAllByRole('button').map((each) => each.textContent)).toEqual(['1x', '2x', '5x', '10x', '30x', '60x'])
    expect(group.getByRole('button', { name: '10x' })).toHaveAttribute('aria-pressed', 'true')
    expect(group.getByRole('button', { name: '1x' })).toHaveAttribute('aria-pressed', 'false')
    await userEvent.click(group.getByRole('button', { name: '60x' }))
    expect(onSpeed).toHaveBeenCalledWith(60)
  })

  it('plays when paused, and steps one second only while paused', async () => {
    const { onPlay, onStep } = setup()
    await userEvent.click(screen.getByRole('button', { name: 'Play' }))
    await userEvent.click(screen.getByRole('button', { name: 'Step one second' }))
    expect(onPlay).toHaveBeenCalledOnce()
    expect(onStep).toHaveBeenCalledOnce()
  })

  it('pauses while playing, with step turned off', async () => {
    const { onPause } = setup({ playing: true })
    expect(screen.getByRole('button', { name: 'Step one second' })).toBeDisabled()
    await userEvent.click(screen.getByRole('button', { name: 'Pause' }))
    expect(onPause).toHaveBeenCalledOnce()
  })

  it("puts the slider over the day's grid, one step a second, naming the time", () => {
    setup({ ts: T0 + 90 * SECOND })
    const slider = screen.getByRole('slider', { name: 'Seek' })
    expect(slider).toHaveAttribute('min', String(GRID.first_ts))
    expect(slider).toHaveAttribute('max', String(GRID.last_ts))
    expect(slider).toHaveAttribute('step', String(SECOND))
    expect(slider).toHaveValue(String(T0 + 90 * SECOND))
    expect(slider).toHaveAttribute('aria-valuetext', '09:16:30 IST')
  })

  it('shades each gap at its place in the day, and counts them', () => {
    setup()
    const shade = screen.getByTestId('gap-shade')
    const left = ((GAP_FROM - GRID.first_ts) / (GRID.last_ts - GRID.first_ts)) * 100
    expect(Number.parseFloat(shade.style.left)).toBeCloseTo(left, 3)
    expect(Number.parseFloat(shade.style.width)).toBeGreaterThan(0)
    expect(screen.getByText('22,460 seconds captured, 1 gap')).toBeInTheDocument()
  })

  it('seeks where a key press leaves the slider', () => {
    const { onSeek } = setup()
    const slider = screen.getByRole('slider', { name: 'Seek' })
    fireEvent.change(slider, { target: { value: String(T0 + SECOND) } })
    fireEvent.keyUp(slider, { key: 'ArrowRight' })
    expect(onSeek).toHaveBeenCalledExactlyOnceWith(T0 + SECOND)
  })

  it('does not seek while the slider is still being moved', () => {
    const { onSeek } = setup()
    fireEvent.change(screen.getByRole('slider', { name: 'Seek' }), { target: { value: String(T0 + SECOND) } })
    expect(onSeek).not.toHaveBeenCalled()
    expect(screen.getByRole('slider', { name: 'Seek' })).toHaveValue(String(T0 + SECOND))
  })

  it('does not seek on a key that moved nothing', () => {
    const { onSeek } = setup()
    fireEvent.keyUp(screen.getByRole('slider', { name: 'Seek' }), { key: 'Tab' })
    expect(onSeek).not.toHaveBeenCalled()
  })
})
