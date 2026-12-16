import { fireEvent, render, screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'
import type { ReplayFill, ReplayState } from '../../src/api/types/replay'
import { Transport } from '../../src/replay/Transport'
import { GAP_FROM, GAP_TO, GRID, PE, SECOND, T0, at, fill, state } from './fixtures'

function setup(shown: ReplayState | null = state(0, { playing: false, speed: 1 }), fills: ReplayFill[] = []) {
  const moves = { play: vi.fn(), pause: vi.fn(), step: vi.fn(), speed: vi.fn(), seek: vi.fn(), by: vi.fn() }
  const { container } = render(<Transport grid={GRID} state={shown} fills={fills} moves={moves} />)
  return { ...moves, ticks: () => [...container.querySelectorAll<HTMLElement>('[data-side]')] }
}

function slider() {
  return screen.getByRole('slider', { name: 'Seek' })
}

function placed(element: HTMLElement) {
  return Number.parseFloat(element.style.left)
}

const SPAN = GRID.last_ts - GRID.first_ts

describe('Transport', () => {
  it('offers exactly the six speeds and shows the one in force', async () => {
    const { speed } = setup(state(0, { speed: 10 }))
    const group = within(screen.getByRole('group', { name: 'Speed' }))
    expect(group.getAllByRole('button').map((each) => each.textContent)).toEqual(['1x', '2x', '5x', '10x', '30x', '60x'])
    expect(group.getByRole('button', { name: '10x' })).toHaveAttribute('aria-pressed', 'true')
    expect(group.getByRole('button', { name: '1x' })).toHaveAttribute('aria-pressed', 'false')
    await userEvent.click(group.getByRole('button', { name: '60x' }))
    expect(speed).toHaveBeenCalledExactlyOnceWith(60)
  })

  it('plays when paused, and steps one second only while paused', async () => {
    const { play, pause, step } = setup()
    await userEvent.click(screen.getByRole('button', { name: 'Play' }))
    await userEvent.click(screen.getByRole('button', { name: 'Step one second' }))
    expect(play).toHaveBeenCalledOnce()
    expect(step).toHaveBeenCalledOnce()
    expect(pause).not.toHaveBeenCalled()
  })

  it('pauses while playing, with step turned off', async () => {
    const { pause, play } = setup(state(0, { playing: true }))
    expect(screen.getByRole('button', { name: 'Step one second' })).toBeDisabled()
    await userEvent.click(screen.getByRole('button', { name: 'Pause' }))
    expect(pause).toHaveBeenCalledOnce()
    expect(play).not.toHaveBeenCalled()
  })

  it.each([
    ['Back five minutes', -300],
    ['Back one minute', -60],
    ['On one minute', 60],
    ['On five minutes', 300],
  ])('goes %s by %i seconds', async (name, seconds) => {
    const { by } = setup()
    await userEvent.click(screen.getByRole('button', { name }))
    expect(by).toHaveBeenCalledExactlyOnceWith(seconds)
  })

  it("puts the slider over the day's grid, one step a second, naming the time", () => {
    setup(state(90, { playing: false }))
    expect(slider()).toHaveAttribute('min', String(GRID.first_ts))
    expect(slider()).toHaveAttribute('max', String(GRID.last_ts))
    expect(slider()).toHaveAttribute('step', String(SECOND))
    expect(slider()).toHaveValue(String(at(90)))
    expect(slider()).toHaveAttribute('aria-valuetext', '09:16:30 IST')
  })

  it("stands at the day's first second, paused, before a state has come", () => {
    setup(null)
    expect(slider()).toHaveValue(String(T0))
    expect(screen.getByRole('button', { name: 'Play' })).toBeInTheDocument()
    expect(screen.getAllByRole('button', { pressed: false })).toHaveLength(6)
  })

  it('shades each gap at its place in the day, and counts them', () => {
    setup()
    const shade = screen.getByTestId('gap-shade')
    expect(placed(shade)).toBeCloseTo(((GAP_FROM - GRID.first_ts) / SPAN) * 100, 3)
    expect(Number.parseFloat(shade.style.width)).toBeCloseTo(((GAP_TO - GAP_FROM) / SPAN) * 100, 3)
    expect(screen.getByRole('region', { name: 'Controls' })).toHaveTextContent('22,460 seconds captured, 1 gap')
  })

  it('lays out the marks key, hidden, before the first fill', () => {
    setup()
    expect(screen.getByText(/▲ buy, ▼ sell/)).toHaveAttribute('data-shown', 'false')
  })

  it('shows the marks key once a fill is reached', () => {
    setup(state(30), [fill(10)])
    expect(screen.getByText(/▲ buy, ▼ sell/)).toHaveAttribute('data-shown', 'true')
  })

  it('ticks each second with fills once a side, at its place in the day', () => {
    const { ticks } = setup(state(400), [fill(225), fill(225, { leg: 1, key: PE.key }), fill(225, { side: 'buy' }), fill(300)])
    expect(ticks().map((tick) => [tick.dataset.side, placed(tick)])).toEqual([
      ['sell', 1],
      ['buy', 1],
      ['sell', expect.closeTo(1.3333, 3)],
    ])
  })

  it('seeks where a key press leaves the slider', () => {
    const { seek } = setup()
    fireEvent.change(slider(), { target: { value: String(at(1)) } })
    fireEvent.keyUp(slider(), { key: 'ArrowRight' })
    expect(seek).toHaveBeenCalledExactlyOnceWith(at(1))
  })

  it('does not seek while the slider is still being moved, and shows where it would go', () => {
    const { seek } = setup()
    fireEvent.change(slider(), { target: { value: String(at(1)) } })
    expect(seek).not.toHaveBeenCalled()
    expect(slider()).toHaveValue(String(at(1)))
    expect(slider()).toHaveAttribute('aria-valuetext', '09:15:01 IST')
    fireEvent.pointerUp(slider())
    expect(seek).toHaveBeenCalledExactlyOnceWith(at(1))
  })

  it('does not seek on a key that moved nothing', () => {
    const { seek } = setup()
    fireEvent.keyUp(slider(), { key: 'Tab' })
    expect(seek).not.toHaveBeenCalled()
  })
})
