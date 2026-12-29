import { readFileSync, readdirSync } from 'node:fs'
import { join } from 'node:path'
import { describe, expect, it } from 'vitest'

const STYLES = join(process.cwd(), 'src', 'styles')
const RULE = /([^{}]+)\{([^{}]*)\}/g

interface Rule {
  where: string
  body: string
}

function rulesOf(file: string): Rule[] {
  const css = readFileSync(join(STYLES, file), 'utf8').replace(/@(?:media|container)[^{]+\{/g, '')
  return [...css.matchAll(RULE)].map(([, selector, body]) => ({ where: `${file} ${selector.trim()}`, body }))
}

function declared({ body }: Rule, property: string) {
  return new RegExp(`(?:^|;)\\s*${property}\\s*:\\s*([^;]+)`).exec(body)?.[1].trim()
}

const RULES = readdirSync(STYLES)
  .filter((name) => name.startsWith('whatIf'))
  .flatMap(rulesOf)

function of(where: string) {
  const found = RULES.filter((each) => each.where === where)
  return (property: string) => found.map((each) => declared(each, property)).findLast((each) => each !== undefined)
}

const CARD = of('whatIfCharts.module.css .column')
const SMALL = of("whatIfCharts.module.css .card[data-big='false']")

describe('the ground of What if', () => {
  it("is the page's own colour under the drawing of a chart alone, and under the page where it fills the screen", () => {
    const onThePage = RULES.filter((rule) => declared(rule, 'background') === 'var(--color-bg)').map(({ where }) => where)
    expect(onThePage).toEqual(['whatIf.module.css .page:fullscreen', 'whatIfCloud.module.css .plot', 'whatIfCloud.module.css .paths'])
  })

  it('is that of a panel in the column beside the charts, as everywhere else', () => {
    expect([CARD('background'), CARD('border'), CARD('border-radius')]).toEqual([
      'var(--color-surface)',
      'var(--hairline) solid var(--color-border)',
      'var(--radius-panel)',
    ])
    expect(RULES.filter(({ where, body }) => /\.card/.test(where) && /background/.test(body))).toEqual([])
  })
})

describe('a chart of the column', () => {
  it('is as high as the column is wide, whatever the divider gives it', () => {
    expect([SMALL('aspect-ratio'), SMALL('justify-self'), SMALL('height')]).toEqual(['1', 'stretch', undefined])
  })

  it('is followed by the plus in the middle of the column', () => {
    expect(of('whatIfCharts.module.css .add')('justify-self')).toBe('center')
  })
})

describe('the row of tabs above it', () => {
  const strip = of("whatIfCharts.module.css .column > [role='tablist']")
  const tab = of("whatIfCharts.module.css .column > [role='tablist'] > button")

  it('scrolls when the tabs do not fit, with a shade at the side where more of them are', () => {
    expect(tab('flex')).toBeUndefined()
    const shades = strip('background')?.split(/,\s*(?=linear-gradient)/) ?? []
    expect(shades.filter((each) => each.endsWith('local')).map((each) => /to (\w+), var\(--color-surface\)/.exec(each)?.[1])).toEqual(['right', 'left'])
    expect(shades.filter((each) => !each.endsWith('local')).map((each) => /to (\w+), var\(--color-border-strong\)/.exec(each)?.[1])).toEqual(['right', 'left'])
  })
})
