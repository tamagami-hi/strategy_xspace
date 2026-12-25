import { describe, expect, it } from 'vitest'
import { daysInOrder } from '../../src/charts/dateAxis'

const LATE = { type: 'scatter', x: ['2026-09-29', '2026-09-30', '2026-09-29'], y: [1, 2, 0] }
const WHOLE = { type: 'scatter', x: ['2026-09-01', '2026-09-02', '2026-09-29', '2026-09-30'], y: [1, 1, 1, 1] }
const LABELS = { xaxis: { type: 'category', title: { text: 'trading day' } } }

describe('days written as labels', () => {
  it('stand in their order when the first line drawn starts after the others', () => {
    expect(daysInOrder(LABELS, [LATE, WHOLE])).toEqual({
      xaxis: { type: 'category', title: { text: 'trading day' }, categoryorder: 'category ascending' },
    })
    expect(LABELS.xaxis).not.toHaveProperty('categoryorder')
  })

  it('are left alone when the figure names its own order, or its labels are not days, or it has no such axis', () => {
    const named = { xaxis: { type: 'category', categoryorder: 'array', categoryarray: ['2026-09-30'] } }
    expect(daysInOrder(named, [LATE, WHOLE])).toBe(named)
    expect(daysInOrder(LABELS, [{ type: 'bar', x: ['Mon', 'Fri'], y: [1, 2] }])).toBe(LABELS)
    expect(daysInOrder(LABELS, [WHOLE, { type: 'bar', x: ['Mon'], y: [1] }])).toBe(LABELS)
    expect(daysInOrder(LABELS, [{ type: 'bar', y: [1] }])).toBe(LABELS)
    const dated = { xaxis: { title: { text: 'trading day' } } }
    expect(daysInOrder(dated, [LATE, WHOLE])).toBe(dated)
    expect(daysInOrder(undefined, [LATE])).toBeUndefined()
  })
})
