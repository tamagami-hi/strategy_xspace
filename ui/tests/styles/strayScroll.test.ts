import { readFileSync, readdirSync } from 'node:fs'
import { join } from 'node:path'
import { describe, expect, it } from 'vitest'

const STYLES = join(process.cwd(), 'src', 'styles')
const RULE = /([^{}]+)\{([^{}]*)\}/g

function declared(body: string, property: string) {
  return new RegExp(`(?:^|;)\\s*${property}\\s*:\\s*([^;]+)`).exec(body)?.[1].trim()
}

function sideways() {
  return readdirSync(STYLES)
    .filter((name) => name.endsWith('.css'))
    .flatMap((name) =>
      [...readFileSync(join(STYLES, name), 'utf8').matchAll(RULE)]
        .filter(([, , body]) => declared(body, 'overflow-x') === 'auto')
        .map(([, selector, body]) => ({ where: `${name} ${selector.trim()}`, body })),
    )
}

describe('what scrolls sideways', () => {
  it('never scrolls down too, as overflow-y would on its own beside overflow-x: auto', () => {
    expect(sideways().length).toBeGreaterThan(0)
    expect(sideways().filter(({ body }) => declared(body, 'overflow-y') !== 'hidden').map(({ where }) => where)).toEqual([])
  })

  it('shows no scrollbar on a row of tabs, whose underline stays inside its box', () => {
    const tabs = sideways().find(({ where }) => where === 'components.module.css .tabList')
    expect(declared(tabs?.body ?? '', 'scrollbar-width')).toBe('none')
    const css = readFileSync(join(STYLES, 'components.module.css'), 'utf8')
    const button = [...css.matchAll(RULE)].find(([, selector]) => selector.trim() === '.tabList button')?.[2] ?? ''
    expect(declared(button, 'margin-bottom')).toBeUndefined()
  })
})
