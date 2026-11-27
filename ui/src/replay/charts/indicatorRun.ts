import type { LineAt } from './candles'
import type { Stepper } from './indicators'

export interface Stream<T> {
  basis: readonly unknown[]
  count: number
  tsAt: (at: number) => number
  sampleAt: (at: number) => T
}

interface Run<S> {
  basis: readonly unknown[]
  settled: number
  state: S
  points: LineAt[][]
}

export interface Advanced {
  points: readonly (readonly LineAt[])[]
  restarted: boolean
}

function continues<S>(run: Run<S> | undefined, stream: Stream<unknown>): run is Run<S> {
  return (
    run !== undefined &&
    run.settled <= stream.count &&
    run.basis.length === stream.basis.length &&
    run.basis.every((each, at) => each === stream.basis[at])
  )
}

function stepped<S, T, V>(from: Run<S>, stream: Stream<T>, stepper: Stepper<S, T, V>, parts: (value: V | null) => readonly (number | null)[]): Run<S> {
  const settled = Math.max(stream.count - 1, from.settled)
  from.points.forEach((line) => line.splice(from.settled))
  let state = from.state
  let held = from.state
  for (let at = from.settled; at < stream.count; at += 1) {
    const next = stepper.step(state, stream.sampleAt(at))
    const ts = stream.tsAt(at)
    parts(next.value).forEach((value, part) => from.points[part].push({ ts, value }))
    state = next.state
    if (at + 1 === settled) {
      held = state
    }
  }
  return { basis: stream.basis, settled, state: held, points: from.points }
}

export function createRun<S, T, V>(stepper: Stepper<S, T, V>, parts: (value: V | null) => readonly (number | null)[], lines: number) {
  let run: Run<S> | undefined

  function advance(stream: Stream<T>): Advanced {
    const kept = continues(run, stream) ? run : undefined
    const from = kept ?? { basis: stream.basis, settled: 0, state: stepper.start, points: Array.from({ length: lines }, () => []) }
    run = stepped(from, stream, stepper, parts)
    return { points: run.points, restarted: kept === undefined }
  }

  return { advance }
}
