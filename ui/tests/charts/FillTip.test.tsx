import { render, screen } from '@testing-library/react'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { FillTip } from '../../src/charts/FillTip'

const ROW = 40
const FILLS = Array.from({ length: 9 }, (_, at) => `fill ${at + 1}`)

function rowsOf(height: number) {
  vi.spyOn(HTMLElement.prototype, 'offsetHeight', 'get').mockImplementation(function tall(this: HTMLElement) {
    return this.getAttribute('role') === 'tooltip' ? this.children.length * height : 0
  })
}

function shown(y: number, height = 350) {
  render(<FillTip at={{ x: 10, y, width: 300, height, lines: FILLS }} />)
  return [...screen.getByRole('tooltip').children].map((line) => line.textContent)
}

describe("the list of a mark's fills", () => {
  afterEach(() => vi.restoreAllMocks())

  it('holds six fills and how many more there are, where they fit above or below the pointer', () => {
    rowsOf(ROW / 2)
    expect(shown(170)).toEqual([...FILLS.slice(0, 6), 'and 3 more'])
  })

  it('holds fewer where each takes more of the chart, so it stays inside it', () => {
    rowsOf(ROW)
    expect(shown(175)).toEqual([...FILLS.slice(0, 3), 'and 6 more'])
  })

  it('has the more room the nearer the pointer is to an edge', () => {
    rowsOf(ROW)
    expect(shown(300)).toEqual([...FILLS.slice(0, 6), 'and 3 more'])
  })

  it('always names one fill', () => {
    rowsOf(ROW * 10)
    expect(shown(175)).toEqual(['fill 1', 'and 8 more'])
  })
})
