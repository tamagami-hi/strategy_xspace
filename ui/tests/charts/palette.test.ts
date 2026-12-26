import { readFileSync, readdirSync } from 'node:fs'
import { join } from 'node:path'
import { describe, expect, it } from 'vitest'
import { type Vision, contrast, deltaE, hueSpread, oklch } from './colourMath'

type Mode = 'light' | 'dark'

const PALETTE = readFileSync(join(process.cwd(), 'src/charts/palette.css'), 'utf8')
const TOKENS = readFileSync(join(process.cwd(), 'src/styles/tokens.css'), 'utf8')
const LIGHT = ':root'
const DARK_SYSTEM = ":root:not([data-theme='light'])"
const DARK_CHOSEN = ":root[data-theme='dark']"

const UI2_SURFACES: Record<Mode, { panel: string; page: string }> = {
  light: { panel: '#FFFFFF', page: '#F4F6F8' },
  dark: { panel: '#12161B', page: '#0B0E11' },
}
const BAND: Record<Mode, [number, number]> = { light: [0.43, 0.77], dark: [0.48, 0.67] }
const CHROMA_FLOOR = 0.1
const CVD_TARGET = 8
const NORMAL_FLOOR = 15
const MARK_CONTRAST = 3
const POLES_APART = 0.1
const STEPS_APART = 0.06
const ONE_HUE_DEGREES = 40
const NEUTRAL_CHROMA = 0.03
const SERIES = 8
const STEPS = 7
const CLOSEST = 10
const VISIONS: Vision[] = ['protan', 'deutan']
const CHART_FILES = [
  ...readdirSync(join(process.cwd(), 'src/charts')).map((name) => `src/charts/${name}`),
  'src/results/Charts.tsx',
  'src/results/slippage/SlippageCharts.tsx',
  'src/pages/sweeps/SurfaceSection.tsx',
]
const STATE_COLOURS = /--color-(warning|unknown|problem|held)/

function declarations(css: string, selector: string) {
  const start = css.indexOf(`${selector} {`)
  if (start < 0) {
    return {}
  }
  const body = css.slice(start + selector.length + 2, css.indexOf('}', start))
  return Object.fromEntries([...body.matchAll(/(--[\w-]+):\s*([^;]+);/g)].map(([, name, value]) => [name, value.trim()]))
}

function chartBlock(selector: string): Record<string, string> {
  return Object.fromEntries(Object.entries(declarations(PALETTE, selector)).filter(([name]) => name.startsWith('--chart-')))
}

function steps(block: Record<string, string>, name: string, count: number) {
  return Array.from({ length: count }, (_, at) => block[`--chart-${name}-${at + 1}`] ?? '')
}

function surfaces(mode: Mode) {
  return Object.values(UI2_SURFACES[mode])
}

function apartFailures(first: string, second: string, what: string) {
  const failures: string[] = []
  for (const vision of VISIONS) {
    const apart = deltaE(first, second, vision)
    if (apart < CVD_TARGET) {
      failures.push(`${what}: ${vision} deltaE ${apart.toFixed(1)}`)
    }
  }
  const seen = deltaE(first, second)
  if (seen < NORMAL_FLOOR) {
    failures.push(`${what}: normal vision deltaE ${seen.toFixed(1)}`)
  }
  return failures
}

function contrastFailures(colours: readonly string[], mode: Mode) {
  return colours.flatMap((colour) =>
    surfaces(mode)
      .filter((surface) => contrast(colour, surface) < MARK_CONTRAST)
      .map((surface) => `${colour} on ${surface}: ${contrast(colour, surface).toFixed(2)}:1`),
  )
}

function categoricalFailures(colours: readonly string[], mode: Mode) {
  const [low, high] = BAND[mode]
  const band = colours.filter((colour) => oklch(colour).l < low || oklch(colour).l > high).map((colour) => `${colour} off the band`)
  const grey = colours.filter((colour) => oklch(colour).c < CHROMA_FLOOR).map((colour) => `${colour} below the chroma floor`)
  const neighbours = colours.slice(1).flatMap((colour, at) => apartFailures(colours[at], colour, `${colours[at]} beside ${colour}`))
  return [...band, ...grey, ...neighbours, ...contrastFailures(colours, mode)]
}

function allApartFailures(colours: readonly string[], others: readonly string[]) {
  return colours.flatMap((colour, at) => [...colours.slice(at + 1), ...others].flatMap((other) => apartFailures(colour, other, `${colour} and ${other}`)))
}

function poleFailures(gain: string, loss: string, mode: Mode) {
  const lightness = Math.abs(oklch(gain).l - oklch(loss).l)
  const apart = lightness < POLES_APART ? [`gain and loss ${lightness.toFixed(3)} apart in lightness`] : []
  return [...apart, ...apartFailures(gain, loss, 'gain and loss'), ...contrastFailures([gain, loss], mode)]
}

function rampFailures(ramp: readonly string[], what: string) {
  const lightness = ramp.map((colour) => oklch(colour).l)
  const rising = lightness[lightness.length - 1] > lightness[0]
  return lightness.slice(1).flatMap((value, at) => {
    const step = rising ? value - lightness[at] : lightness[at] - value
    return step < STEPS_APART ? [`${what} step ${at + 1} to ${at + 2}: ${step.toFixed(3)}`] : []
  })
}

function sequentialFailures(ramp: readonly string[], mode: Mode) {
  const hue = hueSpread(ramp) > ONE_HUE_DEGREES ? [`sequential spans ${hueSpread(ramp).toFixed(0)} degrees of hue`] : []
  return [...rampFailures(ramp, 'sequential'), ...hue, ...contrastFailures([ramp[ramp.length - 1]], mode)]
}

function divergingFailures(scale: readonly string[], gain: string, loss: string) {
  const middle = Math.floor(scale.length / 2)
  const neutral = scale[middle]
  const grey = oklch(neutral).c > NEUTRAL_CHROMA ? [`the midpoint ${neutral} is not a grey`] : []
  const poles = scale[0] === loss && scale[scale.length - 1] === gain ? [] : ['the poles are not the loss and the gain']
  const lossArm = rampFailures(scale.slice(0, middle + 1).toReversed(), 'the loss arm')
  const gainArm = rampFailures(scale.slice(middle), 'the gain arm')
  return [...grey, ...poles, ...lossArm, ...gainArm]
}

describe('the chart palette, one per UI-2 theme', () => {
  const blocks: Record<Mode, Record<string, string>> = { light: chartBlock(LIGHT), dark: chartBlock(DARK_CHOSEN) }

  it("sets the same dark palette for the system's dark setting as for the chosen dark theme", () => {
    expect(Object.keys(blocks.dark).length).toBeGreaterThan(0)
    expect(chartBlock(DARK_SYSTEM)).toEqual(blocks.dark)
  })

  it('switches on the theme selectors of the tokens it sits beside', () => {
    const themed = (css: string) => [...css.matchAll(/^\s*(:root[^{]*data-theme[^{]*)\{/gm)].map(([, selector]) => selector.trim())
    expect(themed(PALETTE).toSorted()).toEqual([DARK_SYSTEM, DARK_CHOSEN].toSorted())
    expect(themed(TOKENS)).toEqual(expect.arrayContaining(themed(PALETTE)))
  })

  for (const mode of ['light', 'dark'] as const) {
    describe(`in the ${mode} theme`, () => {
      const block = blocks[mode]
      const gain = block['--chart-gain'] ?? ''
      const loss = block['--chart-loss'] ?? ''

      it('has eight series that keep the band and chroma, stay apart beside each other under protanopia, deuteranopia and normal vision, and clear 3:1 on the panel and the page', () => {
        const series = steps(block, 'series', SERIES)
        expect(new Set(series).size).toBe(SERIES)
        expect(categoricalFailures(series, mode)).toEqual([])
      })

      it("has ten colours for the ten closest paths, each apart from every other and from the gain, the loss, the market's line and the normal line", () => {
        const ten = steps(block, 'closest', CLOSEST)
        const text = declarations(TOKENS, mode === 'light' ? LIGHT : DARK_CHOSEN)['--color-text'] ?? ''
        const [market] = steps(block, 'series', SERIES)
        expect(allApartFailures(ten, [gain, loss, market, text])).toEqual([])
        expect(contrastFailures(ten, mode)).toEqual([])
      })

      it('has a text colour that clears 3:1 on both surfaces and on the first series, for the range drawn over a bar', () => {
        const text = declarations(TOKENS, mode === 'light' ? LIGHT : DARK_CHOSEN)['--color-text'] ?? ''
        const [bar] = steps(block, 'series', SERIES)
        expect(contrastFailures([text], mode)).toEqual([])
        expect(contrast(text, bar)).toBeGreaterThanOrEqual(MARK_CONTRAST)
      })

      it('has a gain and a loss that differ in lightness, not in hue alone, and clear 3:1 on both surfaces', () => {
        expect(poleFailures(gain, loss, mode)).toEqual([])
      })

      it('has a sequential scale of one hue that steps evenly in lightness', () => {
        expect(sequentialFailures(steps(block, 'sequential', STEPS), mode)).toEqual([])
      })

      it('has a diverging scale from the loss through a grey to the gain, each arm stepping away from the grey', () => {
        expect(divergingFailures(steps(block, 'diverging', STEPS), gain, loss)).toEqual([])
      })
    })
  }
})

describe('unknown on a chart', () => {
  it('has no colour of its own in any chart, so a chart never marks unknown by colour alone (UI-3)', () => {
    const coloured = CHART_FILES.filter((path) => STATE_COLOURS.test(readFileSync(join(process.cwd(), path), 'utf8')))
    expect(CHART_FILES.length).toBeGreaterThan(10)
    expect(coloured).toEqual([])
    expect(STATE_COLOURS.test("token('--color-warning')")).toBe(true)
  })
})

describe('the palette checks, on palettes that must fail them', () => {
  it("refuse UI-2's own dark gain and loss, which differ in hue alone and merge under deuteranopia", () => {
    const failures = poleFailures('#3FB950', '#FF7B72', 'dark')
    expect(failures).toContain('gain and loss 0.039 apart in lightness')
    expect(failures.some((failure) => failure.startsWith('gain and loss: deutan'))).toBe(true)
  })

  it('refuse neighbours that look alike, a grey, a colour off the band and a colour too faint for the surface', () => {
    const failures = categoricalFailures(['#2a78d6', '#2b7ad9', '#808080', '#eda100'], 'light')
    expect(failures).toEqual(
      expect.arrayContaining([
        '#808080 below the chroma floor',
        '#2a78d6 beside #2b7ad9: normal vision deltaE 0.7',
        '#eda100 on #FFFFFF: 2.17:1',
      ]),
    )
    expect(categoricalFailures(['#cde2fb'], 'light')).toContain('#cde2fb off the band')
  })

  it('refuse two of the ten that look alike though they are no neighbours', () => {
    expect(allApartFailures(['#2a78d6', '#b42318', '#2b7ad9'], [])).toContain('#2a78d6 and #2b7ad9: normal vision deltaE 0.7')
  })

  it('refuse a rainbow for a sequential scale and a coloured midpoint for a diverging one', () => {
    expect(sequentialFailures(['#cde2fb', '#eda100', '#0d366b'], 'light')).toContainEqual(
      expect.stringMatching(/^sequential spans \d+ degrees of hue$/),
    )
    expect(divergingFailures(['#b42318', '#2a78d6', '#43957b'], '#43957b', '#b42318')).toContain(
      'the midpoint #2a78d6 is not a grey',
    )
  })
})
