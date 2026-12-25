import type { BreakdownBy } from '../../api/types'

export interface Told {
  table: string
  breakdown?: string
  figure: string
}

interface Asked {
  key: string
  name: string
  about: string
}

export interface EngineQuestion extends Asked {
  by: BreakdownBy
  legsOnly?: boolean
  chart?: string
  chartByLeg?: string
}

export interface AnalysisQuestion extends Asked {
  told: Told
  unit: 'trade' | 'leg' | 'day'
}

export type Question = EngineQuestion | AnalysisQuestion

export interface QuestionGroup {
  name: string
  questions: readonly Question[]
}

const LATER = 'Known only afterwards, so it explains the result and cannot be used to pick trades.'

export const QUESTION_GROUPS: readonly QuestionGroup[] = [
  {
    name: 'When it was entered',
    questions: [
      {
        key: 'dte',
        name: 'Days to expiry',
        about: 'Each trade by how many days were left to expiry when it was entered.',
        by: 'dte',
        chart: 'entry_dte',
      },
      {
        key: 'weekday',
        name: 'Weekday',
        about:
          "Each trade by the day it was entered. The weekday of an expiry has changed over the years (NIFTY's moved from Thursday to Tuesday in 2025), so a weekday can stand for a different number of days to expiry before and after.",
        by: 'weekday',
        chart: 'charts_weekday_mean',
      },
      {
        key: 'hour',
        name: 'Time of entry',
        about: 'Each trade by the time it was entered.',
        by: 'hour',
        chart: 'entry_time',
      },
      { key: 'month', name: 'Month', about: 'Each trade by the month it was entered in.', by: 'month' },
    ],
  },
  {
    name: 'How the trade went',
    questions: [
      {
        key: 'exit_reason',
        name: 'How it closed',
        about: `Each trade by what closed its legs, in the order they closed. ${LATER}`,
        by: 'exit_reason',
        chartByLeg: 'triggers_exit_reason',
      },
      {
        key: 'holding',
        name: 'Time held',
        about: `Each trade by how long it was open. ${LATER}`,
        told: { table: 'charts_breakdowns', breakdown: 'holding', figure: 'charts_holding_mean' },
        unit: 'trade',
      },
      {
        key: 'direction',
        name: 'Sold or bought',
        about: 'Each trade by whether its legs were sold, bought, or both.',
        told: { table: 'charts_breakdowns', breakdown: 'direction', figure: 'charts_direction_mean' },
        unit: 'trade',
      },
      {
        key: 'book',
        name: 'Side',
        about: 'Each trade by the side of the strategy that made it.',
        told: { table: 'charts_breakdowns', breakdown: 'book', figure: 'charts_book_mean' },
        unit: 'trade',
      },
      {
        key: 'leg',
        name: 'Leg',
        about: 'Each leg on its own. The legs of a trade depend on one another, so one leg alone is not the strategy.',
        by: 'leg',
        legsOnly: true,
        chartByLeg: 'charts_leg_mean',
      },
      {
        key: 're_entry',
        name: 'Re-entries',
        about: 'Each leg by whether it was the first entry or an entry again after an exit.',
        told: { table: 'triggers', breakdown: 're_entry', figure: 'triggers_re_entry' },
        unit: 'leg',
      },
      {
        key: 'adjustment',
        name: 'Adjustments',
        about: 'The legs that a stop or a target opened, by the rule that opened them.',
        told: { table: 'triggers', breakdown: 'adjustment', figure: 'triggers_adjustment' },
        unit: 'leg',
      },
    ],
  },
  {
    name: 'What the market was like',
    questions: [
      {
        key: 'vix_band',
        name: 'India VIX',
        about: 'Each trade by the level of India VIX when it was entered.',
        by: 'vix_band',
      },
      {
        key: 'vix_percentile',
        name: 'India VIX against its past',
        about: 'Each trade by how high India VIX was at its entry, against the closes of up to 120 earlier days.',
        told: { table: 'filters', breakdown: 'vix_percentile', figure: 'filters_vix_percentile' },
        unit: 'trade',
      },
      {
        key: 'gap_size',
        name: 'Opening gap',
        about: "Each trade by the size of the day's opening gap, up or down, against earlier days.",
        told: { table: 'filters', breakdown: 'gap_size', figure: 'filters_gap_size' },
        unit: 'trade',
      },
      {
        key: 'event_day',
        name: 'Event days',
        about: 'Each trade by whether the event calendar lists an event on its day.',
        told: { table: 'events', breakdown: 'event_day', figure: 'events_event_day' },
        unit: 'trade',
      },
      {
        key: 'kind',
        name: 'Kind of event',
        about: 'Each trade on an event day by the kind of event. A day of two kinds counts in both.',
        told: { table: 'events', breakdown: 'kind', figure: 'events_kind' },
        unit: 'trade',
      },
      {
        key: 'day_shape',
        name: 'Shape of the day',
        about: `Each trade by whether its day trended or stayed in a range. ${LATER}`,
        told: { table: 'described', breakdown: 'day_shape', figure: 'described_day_shape' },
        unit: 'trade',
      },
      {
        key: 'iv_minus_realised',
        name: 'Implied less actual volatility',
        about: `Each trade by how much more movement the option prices expected than what came. ${LATER}`,
        told: { table: 'described', breakdown: 'iv_minus_realised', figure: 'described_iv_minus_realised' },
        unit: 'trade',
      },
      {
        key: 'terciles',
        name: 'Calm, middle and wild',
        about: 'Each day by how much movement was forecast for it from the days before.',
        told: { table: 'conditioning_terciles', figure: 'conditioning_terciles' },
        unit: 'day',
      },
    ],
  },
]

export const QUESTIONS = QUESTION_GROUPS.flatMap((group) => group.questions)

export function isEngines(question: Question): question is EngineQuestion {
  return 'by' in question
}

export function chartsOf(question: Question) {
  const charts = isEngines(question) ? [question.chart, question.chartByLeg] : [question.told.figure]
  return charts.filter((name) => name !== undefined)
}

export function isAsked(question: Question, drawn: (figure: string) => boolean) {
  return isEngines(question) || drawn(question.told.figure)
}
