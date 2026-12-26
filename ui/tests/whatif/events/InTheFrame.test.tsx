import { screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { ShortWarnings } from '../../../src/whatif/events/ShortWarnings'
import { shownCharts } from '../../replay/lightweightCharts'
import { answer, spotWith } from '../madePicture'
import { SPOT, canvas, fresh, shown } from '../shownChart'

vi.mock('lightweight-charts', async () => (await import('../../replay/lightweightCharts')).fakeCharts())

const FEW = [{ kind: 'few_days', head: 'Few days', rest: ': this rests on 93 past days.' }] as const

describe('a short warning in the real frame', () => {
  beforeEach(fresh)

  it('comes and goes over the same drawn chart, and presses through to its block', async () => {
    const onExplain = vi.fn()
    const { again } = shown({}, answer(), SPOT)
    const drawn = canvas()
    again({}, answer(), { said: <ShortWarnings warnings={FEW} onExplain={onExplain} /> })
    await userEvent.click(screen.getByRole('button', { name: 'Few days: this rests on 93 past days.' }))
    expect(onExplain).toHaveBeenCalledExactlyOnceWith('few_days')
    again({}, answer(), { said: null })
    expect(screen.queryByRole('button', { name: /Few days/ })).not.toBeInTheDocument()
    expect([canvas() === drawn, shownCharts().length]).toEqual([true, 1])
  })

  it('does not stand where no path is drawn', () => {
    const said = <ShortWarnings warnings={FEW} onExplain={vi.fn()} />
    const { again } = shown({}, answer(), SPOT, { said })
    expect(screen.getByRole('button', { name: /Few days/ })).toBeVisible()
    again({}, spotWith({ missing: { edges: 'no_smile' } }), { said })
    expect(screen.queryByRole('button', { name: /Few days/ })).not.toBeInTheDocument()
  })
})
