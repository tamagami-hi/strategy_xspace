import { describe, expect, it } from 'vitest'
import { apart, paintNames, sideBySide } from '../../../src/whatif/charts/lineNames'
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

  it('of the levels stay on their own lines, side by side where two lines run too close, and are left out where no room is', () => {
    const name = (at: number, y: number) => ({ at, x: 4, y, wide: 60 })
    const placed = (right: number) => sideBySide([name(0, 100), name(1, 104), name(2, 140), name(3, 97)], 11, right).map(({ at, x, y }) => [at, x, y])
    expect(placed(400)).toEqual([[3, 4, 97], [0, 64, 100], [1, 124, 104], [2, 4, 140]])
    expect(placed(130)).toEqual([[3, 4, 97], [0, 64, 100], [2, 4, 140]])
  })

  it.each([
    [false, ['R1', 'S3']],
    [true, ['R1']],
  ])('leave out a low level where a long note stands at the foot: %s', (hasLongNote, words) => {
    const { target, painted } = recorder(() => undefined)
    const level = (name: string, at: number) => ({ words: name, minutes: [closeOf(1)], levels: [at], look: 'pivot' as const, across: true })
    const low = target.useMediaCoordinateSpace.bind(target)
    low((scope) => {
      const { height } = (scope as Scope).mediaSize
      paintNames(scope as Scope, { drawing: null, real: null, levels: [level('R1', height / 2), level('S3', height - 4)], closest: [], hasLongNote }, { x: () => 20, y: (at) => at }, THEME)
    })
    expect(painted.filter(({ kind }) => kind === 'text').map((each) => (each as { words: string }).words)).toEqual(words)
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
