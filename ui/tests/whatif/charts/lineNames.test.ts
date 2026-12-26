import { describe, expect, it } from 'vitest'
import { apart, paintNames } from '../../../src/whatif/charts/lineNames'
import type { Scope } from '../../../src/whatif/charts/paint'
import { THEME } from '../../charts/themes'
import { recorder } from '../canvas'
import { closeOf } from '../madePicture'

function ys(from: number[], height = 200) {
  return apart(from.map((y, at) => ({ y, at })), 14, height)
}

describe("the names at the lines' right ends", () => {
  it('stand where the lines end when there is room', () => {
    expect(ys([20, 100, 60]).map(({ y }) => y)).toEqual([20, 100, 60])
  })

  it('move apart when they would lie on each other, each keeping its place in the order from the top', () => {
    const moved = ys([100, 104, 101])
    expect(moved.map(({ y }) => y)).toEqual([100, 128, 114])
    expect(moved.map(({ at }) => at)).toEqual([0, 1, 2])
  })

  it('stay inside the chart, moving up when the lowest would fall out', () => {
    expect(ys([190, 196, 199]).map(({ y }) => y)).toEqual([165, 179, 193])
  })

  it('stand on a rim of the ground they are written on, so they are read over the cloud too', () => {
    const { target, haloed, painted } = recorder(() => undefined)
    const real = { minutes: [closeOf(1)], levels: [100] }
    const place = { x: () => 20, y: () => 50 }
    target.useMediaCoordinateSpace((scope) => paintNames(scope as Scope, { drawing: null, real, levels: [], closest: [] }, place, THEME))
    expect(haloed).toEqual([['The real day', THEME.surface]])
    expect(painted.at(-1)).toMatchObject({ kind: 'text', words: 'The real day', colour: THEME.text })
  })
})
