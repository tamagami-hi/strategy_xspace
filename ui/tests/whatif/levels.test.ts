import { act, renderHook } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import { forgetKept } from '../../src/pages/shell/kept'
import type { NamedLevel } from '../../src/whatif/charts/levels'
import { chartLevels, useChartLevels } from '../../src/whatif/levels'

const PEAK: NamedLevel = { id: 'peak', words: 'Peak 14:36', look: 'peak', paise: 9320 }
const STILL: NamedLevel = { id: 'still', words: 'If nothing moves', look: 'still', paise: [6460, null, 6445] }
const PUT = 'pe:2000000'

function read(of: string | null) {
  let renders = 0
  const view = renderHook(() => {
    renders += 1
    return useChartLevels(of)
  })
  return { view, renders: () => renders }
}

describe('the named lines of the charts', () => {
  it('reach the chart they are for and no other', () => {
    const put = read(PUT)
    const spot = read('spot')
    act(() => chartLevels.put('time', { [PUT]: [PEAK] }))
    expect(put.view.result.current).toEqual([PEAK])
    expect(spot.view.result.current).toEqual([])
    expect(spot.renders()).toBe(1)
  })

  it('stand together when two put lines into one chart, and each takes its own away', () => {
    const { view } = read(PUT)
    act(() => {
      chartLevels.put('time', { [PUT]: [STILL] })
      chartLevels.put('peak', { [PUT]: [PEAK] })
    })
    expect(view.result.current).toEqual([STILL, PEAK])
    act(() => chartLevels.drop('time'))
    expect(view.result.current).toEqual([PEAK])
  })

  it('are none for a chart without a key, and gone at sign-out', () => {
    act(() => chartLevels.put('time', { [PUT]: [PEAK] }))
    expect(read(null).view.result.current).toEqual([])
    const { view } = read(PUT)
    act(() => forgetKept())
    expect(view.result.current).toEqual([])
  })
})
