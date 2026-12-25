type Plain = Record<string, unknown>

const DAY = /^\d{4}-\d{2}-\d{2}/
const IN_ORDER = 'category ascending'

function isPlain(value: unknown): value is Plain {
  return typeof value === 'object' && value !== null && !Array.isArray(value)
}

function areDays(data: readonly unknown[], axis: 'x' | 'y') {
  const labels = data.flatMap((trace) => (isPlain(trace) && Array.isArray(trace[axis]) ? trace[axis].slice(0, 1) : []))
  return labels.length > 0 && labels.every((label) => typeof label === 'string' && DAY.test(label))
}

export function daysInOrder(layout: object | undefined, data: readonly unknown[]): object | undefined {
  const drawn = { ...layout } as Plain
  const unordered = (['x', 'y'] as const).filter((axis) => {
    const labels = drawn[`${axis}axis`]
    return isPlain(labels) && labels.type === 'category' && labels.categoryorder === undefined && areDays(data, axis)
  })
  if (unordered.length === 0) {
    return layout
  }
  const ordered = unordered.map((axis) => [`${axis}axis`, { ...(drawn[`${axis}axis`] as Plain), categoryorder: IN_ORDER }])
  return { ...drawn, ...Object.fromEntries(ordered) }
}
