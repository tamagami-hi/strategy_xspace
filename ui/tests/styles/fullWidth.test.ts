import { readFileSync, readdirSync } from 'node:fs'
import { join } from 'node:path'
import { describe, expect, it } from 'vitest'

const STYLES = join(process.cwd(), 'src', 'styles')
const RULE = /([^{}]+)\{([^{}]*)\}/g
const CAP = /(?:^|;)\s*max-(?:width|inline-size)\s*:\s*([^;]+)/g
const FLOATING_OR_CUT_WITH_DOTS = new Set([
  'components.module.css .tip',
  'results.module.css .pickerText',
  'shell.module.css .userName',
])

interface Cap {
  where: string
  value: string
}

export function capsOf(file: string, css: string): Cap[] {
  const plain = css.replace(/\/\*[\s\S]*?\*\//g, '')
  return [...plain.matchAll(RULE)].flatMap(([, selector, body]) =>
    [...body.matchAll(CAP)].map(([, value]) => ({ where: `${file} ${selector.trim()}`, value: value.trim() })),
  )
}

function caps(): Cap[] {
  return readdirSync(STYLES)
    .filter((name) => name.endsWith('.css'))
    .flatMap((name) => capsOf(name, readFileSync(join(STYLES, name), 'utf8')))
}

describe('the width of a page', () => {
  it('reads a cap wherever a rule sets one, and no media query as one', () => {
    expect(capsOf('a.css', '.page { gap: 1rem; max-width: 100rem; }\n@media (max-width: 48rem) { .page { max-width: 20ch } }')).toEqual([
      { where: 'a.css .page', value: '100rem' },
      { where: 'a.css .page', value: '20ch' },
    ])
  })

  it('is the whole of the window: no page, card, table, form or paragraph stops short', () => {
    const short = caps().filter(({ where, value }) => value !== '100%' && !FLOATING_OR_CUT_WITH_DOTS.has(where))
    expect(short).toEqual([])
  })

  it('is shared by as many tiles, cards and fields as fit it, none of its tracks left empty', () => {
    const filled = readdirSync(STYLES)
      .filter((name) => name.endsWith('.css'))
      .filter((name) => readFileSync(join(STYLES, name), 'utf8').includes('auto-fill'))
    expect(filled).toEqual([])
  })
})
