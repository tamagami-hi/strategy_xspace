type Heard = (time: number | null) => void

export interface Crossed {
  say: (from: string, time: number | null) => void
  hear: (name: string, heard: Heard) => () => void
}

export function createCrossed(): Crossed {
  const heard = new Map<string, Heard>()
  return {
    say: (from, time) => heard.forEach((each, name) => name !== from && each(time)),
    hear: (name, each) => {
      heard.set(name, each)
      return () => heard.delete(name)
    },
  }
}
