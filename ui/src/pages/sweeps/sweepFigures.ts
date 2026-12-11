import { figureLine, figureTitle } from '../../results/analysisLabels'
import { plateauFigure } from '../../results/decisionLabels'

export const WALK_FORWARD_GROUP = 'Walk-forward'
const OVERFITTING = 'Overfitting'
const AROUND = 'Around the best trial'
const PAIRS = 'Parameter pairs'
const OTHER = 'Other figures'
const GROUPS = [WALK_FORWARD_GROUP, OVERFITTING, AROUND, PAIRS, OTHER]
const HELD = "the other parameters held at the best trial's values"
const STABILITY = 'sweep_stability_'
const HEATMAP = 'sweep_heatmap_'

const ABOUT: Record<string, string> = {
  [WALK_FORWARD_GROUP]:
    'The out-of-sample windows stitched together, the parameters each window chose in sample, and whether they sit on a plateau.',
  [OVERFITTING]: 'Whether the trial chosen in sample holds up out of sample, over the combinations of the session groups.',
  [AROUND]: `The objective as one parameter moves, ${HELD}.`,
  [PAIRS]: `The objective over two parameters at a time, ${HELD}.`,
}

type Label = readonly [group: string, title: string, line: string | null]

const FIXED: Record<string, Label> = {
  walk_forward_equity: [
    WALK_FORWARD_GROUP,
    'Stitched out-of-sample equity',
    "The out-of-sample windows' net P&L joined in order; a dotted line marks where each window starts.",
  ],
  walk_forward_parameters: [
    WALK_FORWARD_GROUP,
    'The parameters chosen in each window',
    "The values each window's in-sample best fixed for its out-of-sample days.",
  ],
  walk_forward_scatter: [
    WALK_FORWARD_GROUP,
    'In sample against out of sample',
    "Each window's objective in sample against out of sample.",
  ],
}

const WINDOWED: readonly (readonly [prefix: string, title: string, line: string])[] = [
  [
    'pbo_logit_histogram',
    "The logit of the chosen trial's rank",
    'How the in-sample best ranked out of sample in each combination; at or below zero is overfit.',
  ],
  [
    'pbo_scatter',
    'The chosen trial in and out of sample',
    "Each combination's in-sample best: its daily Sharpe ratio in sample against out of sample.",
  ],
  [
    'cpcv_paths_histogram',
    'CPCV out-of-sample paths',
    'The daily Sharpe ratio of each out-of-sample path; below zero to the left.',
  ],
]

export interface SweepFigure {
  name: string
  title: string
  line: string | null
}

export interface FigureGroup {
  title: string
  about: string | null
  figures: SweepFigure[]
}

function safe(name: string) {
  return name.replace(/[^A-Za-z0-9_]/g, '_')
}

function parameterLabels(parameters: readonly string[]): Record<string, Label> {
  return Object.fromEntries(
    parameters.flatMap((first) => [
      [`${STABILITY}${safe(first)}`, [AROUND, `${first} around the best trial`, `The objective at each value of ${first}, ${HELD}.`]],
      ...parameters
        .filter((second) => second !== first)
        .map((second) => [
          `${HEATMAP}${safe(first)}_${safe(second)}`,
          [PAIRS, `${first} and ${second}`, `The objective across ${first} and down ${second}, ${HELD}.`],
        ]),
    ]),
  )
}

function windowedLabel(name: string): Label | null {
  for (const [prefix, title, line] of WINDOWED) {
    if (name === prefix) {
      return [OVERFITTING, title, line]
    }
    const window = name.startsWith(`${prefix}_`) ? name.slice(prefix.length + 1) : ''
    if (/^\d+$/.test(window)) {
      return [OVERFITTING, `${title}, window ${window}`, line]
    }
  }
  return null
}

function plateauLabel(name: string): Label | null {
  const found = plateauFigure(name)
  return found === null ? null : [WALK_FORWARD_GROUP, ...found]
}

function prefixLabel(name: string): Label {
  if (name.startsWith(STABILITY)) {
    return [AROUND, `${name.slice(STABILITY.length)} around the best trial`, null]
  }
  if (name.startsWith(HEATMAP)) {
    return [PAIRS, name.slice(HEATMAP.length), null]
  }
  return [OTHER, figureTitle(name), figureLine(name)]
}

export function figureGroups(figures: readonly string[], parameters: readonly string[], walkForward: boolean): FigureGroup[] {
  const named = parameterLabels(parameters)
  const labelOf = (name: string) => FIXED[name] ?? named[name] ?? plateauLabel(name) ?? windowedLabel(name) ?? prefixLabel(name)
  const labelled = figures.map((name) => [name, labelOf(name)] as const)
  return GROUPS.map((title) => ({
    title,
    about: ABOUT[title] ?? null,
    figures: labelled
      .filter(([, [group]]) => group === title)
      .map(([name, [, shown, line]]) => ({ name, title: shown, line })),
  })).filter((group) => group.figures.length > 0 || (walkForward && group.title === WALK_FORWARD_GROUP))
}
