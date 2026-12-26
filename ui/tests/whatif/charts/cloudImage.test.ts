import { describe, expect, it } from 'vitest'
import { cloudPixels } from '../../../src/whatif/charts/cloudImage'

const COLOUR = '#5b6474'
const GRID = { paths: 8, counts: [[0, 0, 8, 0], [0, 2, 5, 1], [1, 3, 3, 1]] }

function strengths() {
  const { width, height, data } = cloudPixels(GRID, COLOUR)
  return Array.from({ length: height }, (_, row) => Array.from({ length: width }, (_, column) => data[(row * width + column) * 4 + 3]))
}

describe('the pixels of a cloud', () => {
  it('have the highest level in the top row and one column a minute', () => {
    expect(strengths().map((row) => row.map((strength) => strength > 0))).toEqual([
      [false, true, true],
      [true, true, true],
      [false, true, true],
      [false, false, true],
    ])
  })

  it('are stronger where more paths run, by the count alone whatever the minute, and absent where none does', () => {
    const { data } = cloudPixels({ paths: 8, counts: [[0, 1, 2, 3], [5, 8, 3, 1]] }, COLOUR)
    const of = (row: number, column: number) => data[(row * 2 + column) * 4 + 3]
    const [none, one, two, three, five, eight] = [of(3, 0), of(2, 0), of(1, 0), of(0, 0), of(3, 1), of(2, 1)]
    expect(none).toBe(0)
    expect([one < two, two < three, three < five, five < eight]).toEqual([true, true, true, true])
    expect([of(1, 1), of(0, 1)]).toEqual([three, one])
  })

  it('take one colour, the one given', () => {
    const { data } = cloudPixels(GRID, COLOUR)
    const colours = Array.from({ length: data.length / 4 }, (_, at) => [...data.slice(at * 4, at * 4 + 4)]).filter(([, , , alpha]) => alpha > 0)
    expect(new Set(colours.map(([red, green, blue]) => `${red} ${green} ${blue}`))).toEqual(new Set(['91 100 116']))
  })

  it('are none without a minute', () => {
    expect(cloudPixels({ paths: 8, counts: [] }, COLOUR)).toMatchObject({ width: 0, height: 0 })
    expect(cloudPixels(GRID, COLOUR)).toMatchObject({ width: 3, height: 4 })
  })
})
