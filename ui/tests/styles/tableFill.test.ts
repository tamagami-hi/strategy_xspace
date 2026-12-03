import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { describe, expect, it } from 'vitest'

const STYLES = join(process.cwd(), 'src', 'styles')
const RULE = /([^{}]+)\{([^{}]*)\}/g

function declared(file: string, selector: string, property: string) {
  return [...readFileSync(join(STYLES, file), 'utf8').matchAll(RULE)]
    .filter(([, found]) => found.trim() === selector)
    .map(([, , body]) => new RegExp(`(?:^|;)\\s*${property}\\s*:\\s*([^;]+)`).exec(body)?.[1].trim())
    .find((value) => value !== undefined)
}

describe("a table's panel", () => {
  it('is at most one window tall under the top bar, less the page end, before its room is measured', () => {
    expect(declared('components.module.css', '.scroller', 'max-height')).toBe(
      'calc(100dvh - var(--bar-height) - var(--hairline) - var(--page-end))',
    )
  })

  it('reads the top bar and the page end from the tokens the shell is laid out by', () => {
    expect(declared('tokens.css', ':root', '--bar-height')).toBe('3.75rem')
    expect(declared('tokens.css', ':root', '--page-end')).toBe('2.5rem')
    expect(declared('shell.module.css', '.bar', 'min-height')).toBe('var(--bar-height)')
    expect(declared('shell.module.css', '.content', 'padding')).toBe('1.375rem 1.75rem var(--page-end)')
  })
})
