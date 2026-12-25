import { fireEvent, render, screen } from '@testing-library/react'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { LegsTable } from '../../../src/results/trades/LegsTable'
import { instrument, tradeColumns } from '../../../src/results/tradeColumns'
import { TRADE } from '../fixtures'

const COLUMNS = tradeColumns('r1').filter(({ key }) => ['entry', 'net', 'instrument'].includes(key))
const LABEL = 'Legs of a trade'

describe("the columns of a trade's legs", () => {
  afterEach(() => {
    vi.restoreAllMocks()
  })

  it('are as wide as each is set, so the table is as wide as all of them and none moves with its values', () => {
    render(<LegsTable label={LABEL} columns={COLUMNS} legs={[TRADE]} />)
    expect(screen.getByRole('table', { name: LABEL }).style.width).toBe('35rem')
  })

  it('give a value cut short its whole text when pointed at, and leave the table around them alone', () => {
    vi.spyOn(HTMLElement.prototype, 'clientWidth', 'get').mockReturnValue(100)
    vi.spyOn(HTMLElement.prototype, 'scrollWidth', 'get').mockReturnValue(300)
    const around = vi.fn()
    render(
      <div onPointerOver={around}>
        <LegsTable label={LABEL} columns={COLUMNS} legs={[TRADE]} />
      </div>,
    )
    const cut = screen.getByRole('cell', { name: instrument(TRADE) })
    fireEvent.pointerOver(cut)
    expect(cut).toHaveAttribute('title', instrument(TRADE))
    expect(around).not.toHaveBeenCalled()
  })
})
