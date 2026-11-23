import { useState } from 'react'

const FOLDED = 'ssp-menu-folded'

function storedFolds(): readonly string[] {
  try {
    const found: unknown = JSON.parse(localStorage.getItem(FOLDED) ?? '[]')
    return Array.isArray(found) && found.every((each) => typeof each === 'string') ? found : []
  } catch {
    return []
  }
}

function keepFolds(folded: readonly string[]) {
  try {
    if (folded.length === 0) {
      localStorage.removeItem(FOLDED)
    } else {
      localStorage.setItem(FOLDED, JSON.stringify(folded))
    }
  } catch {
    return
  }
}

export function useFolded() {
  const [folded, setFolded] = useState(storedFolds)
  function toggle(group: string) {
    const next = folded.includes(group) ? folded.filter((each) => each !== group) : [...folded, group]
    setFolded(next)
    keepFolds(next)
  }
  return [folded, toggle] as const
}
