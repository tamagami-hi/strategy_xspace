import { render, screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'
import { Clock, LayoutPicker } from '../../src/replay/Strip'
import { T0, at, state } from './fixtures'

describe('Clock', () => {
  it('tells the second in IST, the spot, the VIX and whether it plays', () => {
    render(<Clock ts={at(65)} state={state(65)} />)
    expect(screen.getByRole('timer', { name: 'Replay clock' })).toHaveTextContent('09:16:05')
    expect(screen.getByText('Spot ₹25,000.65')).toBeInTheDocument()
    expect(screen.getByText('VIX 14.25')).toBeInTheDocument()
    expect(screen.getByText('Playing at 60x')).toBeInTheDocument()
  })

  it('says an unknown spot and an unknown VIX in words, never a zero', () => {
    render(<Clock ts={T0} state={state(0, { spot_paise: null, vix_x100: null, playing: false })} />)
    expect(screen.getByText('Spot unknown')).toBeInTheDocument()
    expect(screen.getByText('VIX unknown')).toBeInTheDocument()
    expect(screen.queryByText(/₹/)).not.toBeInTheDocument()
    expect(screen.getByText('Paused')).toBeInTheDocument()
  })

  it('keeps the play chip as wide as its widest words, whatever it says', () => {
    render(<Clock ts={T0} state={state(0, { playing: false })} />)
    const chip = screen.getByText('Paused').closest('[data-playing]')
    expect(chip).toHaveAttribute('data-widest', 'Playing at 60x')
  })

  it('says nothing of the spot before a state has come', () => {
    render(<Clock ts={T0} state={null} />)
    expect(screen.getByRole('timer', { name: 'Replay clock' })).toHaveTextContent('09:15:00')
    expect(screen.queryByText(/Spot/)).not.toBeInTheDocument()
    expect(screen.queryByText(/VIX/)).not.toBeInTheDocument()
  })
})

describe('LayoutPicker', () => {
  it('offers each layout by name, shows the one in force and asks for the one pressed', async () => {
    const onLayout = vi.fn()
    render(<LayoutPicker layout="rows" onLayout={onLayout} />)
    const group = within(screen.getByRole('group', { name: 'Charts shown' }))
    expect(group.getAllByRole('button').map((each) => each.getAttribute('aria-label'))).toEqual([
      'One chart',
      'Two charts side by side',
      'Two charts, one above the other',
      'One large chart and two small',
      'Four charts',
    ])
    expect(group.getAllByRole('button', { pressed: true })).toEqual([group.getByRole('button', { name: 'Two charts, one above the other' })])
    await userEvent.click(group.getByRole('button', { name: 'Four charts' }))
    expect(onLayout).toHaveBeenCalledExactlyOnceWith('four')
  })
})
