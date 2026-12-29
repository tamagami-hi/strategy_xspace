import { describe, expect, it } from 'vitest'
import { MANUAL_IDS, MANUALS } from '../../../src/pages/docs/manuals'
import { linkTarget, renderManual, slugOf } from '../../../src/pages/docs/renderManual'

const IDS = ['strategies', 'sweeps'] as const

function parsed(html: string) {
  const holder = document.createElement('div')
  holder.innerHTML = html
  return holder
}

function rendered(source: string, id = 'sweeps') {
  const manual = renderManual({ id, source }, IDS)
  return { ...manual, dom: parsed(manual.html) }
}

describe('slugOf', () => {
  it.each([
    ['Worked example: from a sweep to a hold-out', 'worked-example-from-a-sweep-to-a-hold-out'],
    ['Walk-forward (step 2)', 'walk-forward-step-2'],
    ['Re-entry, momentum and lazy legs', 're-entry-momentum-and-lazy-legs'],
    ['Overall risk and overall re-entry', 'overall-risk-and-overall-re-entry'],
    ['The `parameters` object', 'the-parameters-object'],
    ['Units', 'units'],
  ])('spells %s as GitHub does, %s', (text, slug) => {
    expect(slugOf(text)).toBe(slug)
  })
})

describe('a heading with a code span or a repeated name', () => {
  it('lists a code span as its plain text and slugs it from that text', () => {
    const { headings } = rendered('# M\n\n## The `<x>` & `y` rule\n')
    expect(headings.at(1)).toEqual({ id: 'sweeps-the-x--y-rule', text: 'The <x> & y rule', depth: 2 })
  })

  it('never gives a repeat the id a literal heading already has', () => {
    const { dom } = rendered('# M\n\n## Step\n\n## Step\n\n## Step 1\n')
    expect([...dom.querySelectorAll('h3[id]')].map((each) => each.id)).toEqual(['sweeps-step', 'sweeps-step-1', 'sweeps-step-1-1'])
  })
})

describe('the heading ids', () => {
  it('names the manual by its own id and each heading below it by the manual and its slug', () => {
    const { dom, title, headings } = rendered('# Sweeps and luck\n\n## Worked example: from a sweep to a hold-out\n\n### Strike rules\n')
    expect(title).toBe('Sweeps and luck')
    expect([...dom.querySelectorAll('[id]')].map((each) => each.id)).toEqual([
      'sweeps',
      'sweeps-worked-example-from-a-sweep-to-a-hold-out',
      'sweeps-strike-rules',
    ])
    expect(headings).toEqual([
      { id: 'sweeps', text: 'Sweeps and luck', depth: 1 },
      { id: 'sweeps-worked-example-from-a-sweep-to-a-hold-out', text: 'Worked example: from a sweep to a hold-out', depth: 2 },
      { id: 'sweeps-strike-rules', text: 'Strike rules', depth: 3 },
    ])
  })

  it('suffixes a repeated heading -1, -2, as GitHub does', () => {
    const { headings } = rendered('# T\n\n## Examples\n\n## Examples\n\n### Examples\n')
    expect(headings.map((each) => each.id)).toEqual(['sweeps', 'sweeps-examples', 'sweeps-examples-1', 'sweeps-examples-2'])
  })

  it('lets every heading take the focus a jump gives it, one level below the page title', () => {
    const { dom } = rendered('# T\n\n## Units\n\n### Strike rules\n')
    expect([...dom.querySelectorAll('h2, h3, h4')].map((each) => [each.tagName, each.getAttribute('tabindex')])).toEqual([
      ['H2', '-1'],
      ['H3', '-1'],
      ['H4', '-1'],
    ])
    expect(dom.querySelector('h1')).toBeNull()
  })

  it('keeps the words of a heading with code, marked up, and its plain text for the contents', () => {
    const { dom, headings } = rendered('# T\n\n## The `parameters` object\n')
    expect(dom.querySelector('#sweeps-the-parameters-object code')?.textContent).toBe('parameters')
    expect(headings[1].text).toBe('The parameters object')
  })
})

describe('linkTarget', () => {
  it.each([
    ['#run-settings', { kind: 'anchor', href: '#sweeps-run-settings' }],
    ['strategies.md#run-settings', { kind: 'anchor', href: '#strategies-run-settings' }],
    ['strategies.md', { kind: 'anchor', href: '#strategies' }],
    ['sweeps.md#worked-example-from-a-sweep-to-a-hold-out', { kind: 'anchor', href: '#sweeps-worked-example-from-a-sweep-to-a-hold-out' }],
    ['https://example.com/a', { kind: 'away', href: 'https://example.com/a' }],
    ['http://example.com', { kind: 'away', href: 'http://example.com' }],
    ['../plans/next/http-api.md', { kind: 'text' }],
    ['../engine/next/strategy-spec.md', { kind: 'text' }],
    ['underlyings.md', { kind: 'text' }],
    ['mailto:someone@example.com', { kind: 'text' }],
  ])('takes %s to %j', (href, target) => {
    expect(linkTarget(href, 'sweeps', IDS)).toEqual(target)
  })
})

describe('the links of a manual', () => {
  it('jumps within the page to the manuals it shows', () => {
    const { dom } = rendered('# T\n\nSee [run settings](strategies.md#run-settings), [the manual](strategies.md) and [below](#units).\n')
    expect([...dom.querySelectorAll('a')].map((link) => [link.textContent, link.getAttribute('href')])).toEqual([
      ['run settings', '#strategies-run-settings'],
      ['the manual', '#strategies'],
      ['below', '#sweeps-units'],
    ])
  })

  it('opens a web address in a new tab that is not told where it came from', () => {
    const { dom } = rendered('# T\n\n[a site](https://example.com/a "the site")\n')
    const link = dom.querySelector('a')
    expect(link?.getAttribute('href')).toBe('https://example.com/a')
    expect(link?.getAttribute('target')).toBe('_blank')
    expect(link?.getAttribute('rel')).toBe('noreferrer')
    expect(link?.getAttribute('title')).toBe('the site')
  })

  it('shows a link into the private repository as its words alone', () => {
    const { dom } = rendered('# T\n\nChecked against [http-api](../plans/next/http-api.md) §5 and [`underlyings`](underlyings.md).\n')
    expect(dom.querySelectorAll('a')).toHaveLength(0)
    expect(dom.textContent).toContain('Checked against http-api §5 and underlyings.')
    expect(dom.querySelector('code')?.textContent).toBe('underlyings')
  })
})

describe('the rest of the Markdown', () => {
  it('wraps a table so a wide one scrolls sideways on its own', () => {
    const { dom } = rendered('# T\n\n| A | B |\n| --- | --- |\n| `x` | 1 |\n')
    const table = dom.querySelector('table')
    expect(table?.parentElement?.tagName).toBe('DIV')
    expect(table?.parentElement?.className).not.toBe('')
    expect([...dom.querySelectorAll('th')].map((cell) => cell.textContent)).toEqual(['A', 'B'])
  })

  it('shows any raw HTML as its text, never as markup', () => {
    const { dom } = rendered('# T\n\n<b onclick="x()">bold</b> and <script>alert(1)</script>\n')
    expect(dom.querySelector('b, script')).toBeNull()
    expect(dom.textContent).toContain('<b onclick="x()">bold</b>')
  })

  it('keeps nested lists, code blocks and inline code', () => {
    const { dom } = rendered('# T\n\n- one\n  - inner\n- two\n\n```json\n{"a": 1}\n```\n\nUse `k`.\n')
    expect(dom.querySelector('ul ul li')?.textContent).toBe('inner')
    expect(dom.querySelector('pre code')?.textContent).toBe('{"a": 1}\n')
    expect(dom.querySelector('p code')?.textContent).toBe('k')
  })
})

describe('the seven manuals as served', () => {
  const all = MANUALS.map((manual) => renderManual(manual, MANUAL_IDS))
  const ids = new Set(all.flatMap((manual) => manual.headings.map((heading) => heading.id)))

  it('are the getting started, strategies, expressions, sweeps, simulator, What if and Claude manuals, in that order, each under its own title', () => {
    expect(MANUALS.map((manual) => [manual.id, manual.file])).toEqual([
      ['getting-started', 'getting-started.md'],
      ['strategies', 'strategies.md'],
      ['expressions', 'expressions.md'],
      ['sweeps', 'sweeps.md'],
      ['simulator', 'simulator.md'],
      ['what-if', 'what-if.md'],
      ['claude', 'claude.md'],
    ])
    expect(all.map((manual) => manual.title)).toEqual([
      'Getting started with StrategySpace',
      'Writing a strategy: the document',
      'The expression language',
      'Parameters, sweeps and telling a real edge from a lucky one',
      'Trading a day by hand: the option simulator',
      'What if: the ways the rest of a day could go',
      'Connect Claude',
    ])
  })

  it('have the heading a deep link names', () => {
    expect(ids).toContain('sweeps-worked-example-from-a-sweep-to-a-hold-out')
    expect(ids).toContain('strategies-run-settings')
    expect(ids).toContain('getting-started-the-pages')
    expect(ids).toContain('expressions-worked-examples')
    expect(ids).toContain('simulator-alerts')
  })

  it('give no in-page link a heading the page does not have', () => {
    const dangling = all.flatMap((manual) =>
      [...parsed(manual.html).querySelectorAll('a[href^="#"]')]
        .map((link) => link.getAttribute('href')?.slice(1) ?? '')
        .filter((id) => !ids.has(id))
        .map((id) => `${manual.id}: #${id}`),
    )
    expect(dangling).toEqual([])
  })

  it('lead nowhere off the page but to a web address', () => {
    const away = all.flatMap((manual) =>
      [...parsed(manual.html).querySelectorAll('a')]
        .map((link) => link.getAttribute('href') ?? '')
        .filter((href) => !href.startsWith('#') && !/^https?:\/\//.test(href)),
    )
    expect(away).toEqual([])
  })

  it('repeat no heading id across the page', () => {
    const every = all.flatMap((manual) => manual.headings.map((heading) => heading.id))
    expect(every.length).toBe(ids.size)
  })
})
