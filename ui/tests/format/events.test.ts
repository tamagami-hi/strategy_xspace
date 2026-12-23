import { readFileSync, readdirSync, statSync } from 'node:fs'
import { join } from 'node:path'
import { describe, expect, it } from 'vitest'
import { EVENTS, eventName } from '../../src/format/events'

const CORE = join(process.cwd(), '..', 'crates', 'ssp-core', 'src')
const WRITERS = ['backtest', 'sim', 'spec']
const CONST = /const ([A-Z_]+): &str\s*=\s*"([a-z_]+)";/g
const LOGGED = /\.(?:event|note)\(\s*[^,]+,\s*(?:"([a-z_]+)"|([A-Z_]+)),/g
const BUILT = /\bkind: (?:"([a-z_]+)"\.to_string\(\)|([A-Z_]+)\.to_string\(\)),/g
const OVERALL = /\bkind: "([a-z_]+)",/g
const NOT_SPELLED_WHERE_LOGGED = ['decisions_held_to_close', 'decisions_resumed', 'overall_stop', 'overall_trail']

function sources(folder: string): string[] {
  return readdirSync(folder).flatMap((name) => {
    const path = join(folder, name)
    return statSync(path).isDirectory() ? sources(path) : name.endsWith('.rs') ? [readFileSync(path, 'utf8')] : []
  })
}

function kindsIn(text: string) {
  const named = new Map([...text.matchAll(CONST)].map(([, name, kind]) => [name, kind]))
  return [LOGGED, BUILT]
    .flatMap((pattern) => [...text.matchAll(pattern)])
    .map(([, kind, name]) => kind ?? named.get(name) ?? name)
}

function written() {
  const texts = WRITERS.flatMap((folder) => sources(join(CORE, folder)))
  const quoted = new Map(sources(CORE).flatMap((text) => [...text.matchAll(CONST)].map(([, name, kind]) => [name, kind] as const)))
  const overall = [...readFileSync(join(CORE, 'spec', 'overall.rs'), 'utf8').matchAll(OVERALL)].map(([, kind]) => kind)
  const logged = texts.flatMap(kindsIn).map((kind) => quoted.get(kind) ?? kind)
  return [...new Set([...logged, ...overall, ...NOT_SPELLED_WHERE_LOGGED])].toSorted()
}

describe("the decision log's kinds", () => {
  it('reads the kinds the engine writes from its source', () => {
    const kinds = written()
    expect(kinds).toEqual(expect.arrayContaining(['daily_limit', 'floor_wait_ended', 'one_at_a_time_pick', 'order', 'touch_crossed', 'warm_up_short']))
    expect(kinds.filter((kind) => !/^[a-z_]+$/.test(kind))).toEqual([])
  })

  it('offers every kind the engine writes in the filter, by a name in plain words', () => {
    const offered = new Set<string>(EVENTS.map(([kind]) => kind))
    expect(written().filter((kind) => !offered.has(kind))).toEqual([])
  })

  it('lists each kind once, in order, with a name of its own', () => {
    const kinds = EVENTS.map(([kind]) => kind)
    expect(kinds).toEqual([...new Set(kinds)].toSorted())
    expect(new Set(EVENTS.map(([, name]) => name)).size).toBe(EVENTS.length)
  })

  it('shows a kind of a later release by its own words', () => {
    expect(eventName('a_later_kind')).toBe('a later kind')
  })
})
