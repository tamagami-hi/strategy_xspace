import { describe, expect, it } from 'vitest'
import type { Problem } from '../../src/api/types'
import { type Draft, parameter, straddle } from '../../src/builder/draft'
import { SECTIONS, type SectionKey, sectionMark } from '../../src/builder/sections'

function markOf(key: SectionKey, patch: Partial<Draft> = {}, issues: Problem[] = []) {
  const section = SECTIONS.find((each) => each.key === key)
  if (!section) {
    throw new Error(`no section ${key}`)
  }
  return sectionMark(section, { ...straddle(), ...patch }, issues)
}

describe("the builder's sections", () => {
  it('come in the order a strategy is thought through', () => {
    expect(SECTIONS.map((each) => each.title)).toEqual([
      'Basics and instrument',
      'Timing',
      'Entry',
      'Legs',
      'Exits and risk',
      'Filters',
      'Parameters',
      'Execution',
    ])
  })

  it('mark the straddle done, but its unset slippage warned and its empty parameters unset', () => {
    const marks = Object.fromEntries(SECTIONS.map((each) => [each.key, markOf(each.key)]))
    expect(marks).toEqual({
      basics: 'done',
      timing: 'done',
      entry: 'done',
      legs: 'done',
      exits: 'done',
      filters: 'done',
      parameters: 'unset',
      execution: 'warned',
    })
    expect(markOf('execution', { slippage: '0.5' })).toBe('done')
  })

  it("mark a section wrong for a refused path of its own, and warned for a warning's", () => {
    const refused: Problem = { path: '/legs/1/lots', problem: 'E_TYPE', message: 'lots is a whole number' }
    const warned: Problem = { path: '/underlying', code: 'W_NOT_BACKTESTABLE', message: 'no lot size' }
    expect(markOf('legs', {}, [refused])).toBe('wrong')
    expect(markOf('timing', {}, [refused])).toBe('done')
    expect(markOf('basics', {}, [warned])).toBe('warned')
    expect(markOf('exits', {}, [{ path: '/exit_conditions/0/expr', problem: 'E_EXPR_PARSE' }])).toBe('wrong')
  })

  it('mark wrong what the form itself names wrong', () => {
    expect(markOf('timing', { entryKind: 'momentum', entry: 'at' })).toBe('wrong')
    expect(markOf('filters', { excludedDates: '2026-02-30' })).toBe('wrong')
    expect(markOf('execution', { slippage: '0.5', ruinLevel: '150' })).toBe('wrong')
    const twice = [
      { ...parameter(), name: 'x', value: '1' },
      { ...parameter(), name: 'x', value: '2' },
    ]
    expect(markOf('parameters', { parameters: twice })).toBe('wrong')
    expect(markOf('parameters', { parameters: [twice[0]] })).toBe('done')
  })

  it('mark unset filters that keep every day, and exits with nothing set', () => {
    const everyDay: Partial<Draft> = { dteEvery: true }
    expect(markOf('filters', everyDay)).toBe('unset')
    expect(markOf('filters', { ...everyDay, vixOp: 'above', vixValue: '15' })).toBe('done')
    expect(markOf('exits', { overallStop: '' })).toBe('unset')
    expect(markOf('exits', { overallStop: '', exits: [{ expr: 'mtm < 0', exit: 'all' }] })).toBe('done')
    expect(markOf('exits', { overallStopKind: 'none' })).toBe('unset')
    expect(markOf('exits', { overallStopKind: 'none', dailyMaxLoss: '8000' })).toBe('done')
    expect(markOf('exits', { overallStopKind: 'none', overallReentryKind: 're_asap' })).toBe('done')
  })
})
