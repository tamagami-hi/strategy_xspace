import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { describe, expect, it } from 'vitest'

const STYLES = join(process.cwd(), 'src', 'styles')
const RULE = /([^{}]+)\{([^{}]*)\}/g

function rules(file: string) {
  return [...readFileSync(join(STYLES, file), 'utf8').matchAll(RULE)].map(([, selector, body]) => ({
    selector: selector.trim().replace(/\s+/g, ' '),
    body,
  }))
}

function declared(file: string, selector: string, property: string) {
  return rules(file)
    .filter((rule) => rule.selector === selector)
    .map((rule) => new RegExp(`(?:^|;)\\s*${property}\\s*:\\s*([^;]+)`).exec(rule.body)?.[1].trim())
    .find((value) => value !== undefined)
}

describe("a table's layout", () => {
  it('takes its widths from its columns, never from the rows it draws', () => {
    expect(declared('components.module.css', '.table', 'table-layout')).toBe('fixed')
  })

  it('cuts a line too long for its column with an ellipsis, in the head and the rows', () => {
    const cells = '.table th, .table td'
    expect(declared('components.module.css', cells, 'white-space')).toBe('nowrap')
    expect(declared('components.module.css', cells, 'overflow')).toBe('hidden')
    expect(declared('components.module.css', cells, 'text-overflow')).toBe('ellipsis')
  })

  it('wraps a column of words inside its declared width, with no width of its own', () => {
    const wrap = ".table td[data-text='wrap']"
    expect(declared('components.module.css', wrap, 'white-space')).toBe('normal')
    expect(declared('components.module.css', wrap, 'min-width')).toBeUndefined()
  })

  it("lets a figure's basis go to a second line rather than cut it", () => {
    expect(declared('runs.module.css', '.basis', 'white-space')).toBe('normal')
  })
})
