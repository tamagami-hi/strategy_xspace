import { readFileSync, readdirSync } from 'node:fs'
import { join } from 'node:path'
import { describe, expect, it } from 'vitest'
import { FIRST_SHARE } from '../../src/whatif/share'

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

describe('the two sides', () => {
  const split = of('whatIfCharts.module.css .split')

  function widthsAt(width: number, share: number) {
    const sum = (words: string) =>
      words
        .replace(/calc\(|\)/g, '')
        .replace('var(--big-share', `${share}%`)
        .split(' - ')
        .map((each) => (each.endsWith('%') ? (parseFloat(each) / 100) * width : parseFloat(each)))
        .reduce((left, each) => left - each)
    const [, between, least, wanted, most] = /^minmax\(0, 1fr\) (\S+)rem clamp\((.+?), (.+), (.+)\)$/.exec(split('grid-template-columns') ?? '') ?? []
    const column = Math.max(sum(least), Math.min(sum(wanted), sum(most)))
    return [width - Number(between) - column, column]
  }

  it('are equally wide at first, at every width that has room for both', () => {
    expect(split('--big-share')).toBe(`${FIRST_SHARE}%`)
    for (const width of [56, 61, 66.4, 106]) {
      const [big, column] = widthsAt(width, FIRST_SHARE)
      expect(big).toBeCloseTo(column, 9)
    }
  })

  it('keep the least that each of them needs, where the line between them would leave less', () => {
    expect(widthsAt(100, 95)[1]).toBe(21)
    expect(widthsAt(100, 5)[0]).toBe(27)
  })

  it('have the height that the window leaves below them, and the column scrolls by itself', () => {
    expect(split('height')).toBe('max(20rem, calc(100dvh - var(--work-top, 12rem) - var(--space-3)))')
    expect(of("whatIfCharts.module.css .column > [role='tabpanel']")('overflow-y')).toBe('auto')
  })
})

describe('a chart of the column', () => {
  it('is as high as the column is wide, whatever the divider gives it', () => {
    expect([SMALL('aspect-ratio'), SMALL('justify-self'), SMALL('height')]).toEqual(['1', 'stretch', undefined])
  })

  it('is followed by the plus in the middle of the column', () => {
    expect(of('whatIfCharts.module.css .add')('justify-self')).toBe('center')
    expect(of('whatIfCharts.module.css .list > .add')('grid-column')).toBe('1 / -1')
  })

  it('has one beside it where the half is so wide that a square would be higher than the window', () => {
    const css = readFileSync(join(STYLES, 'whatIfCharts.module.css'), 'utf8')
    expect(css).toMatch(/@container column \(min-width: 40rem\) \{\s*\.list \{\s*grid-template-columns: repeat\(2, minmax\(0, 1fr\)\);/)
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
