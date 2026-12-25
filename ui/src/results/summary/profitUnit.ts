import { useState } from 'react'

const STORED = 'ssp-profit-unit'

export type ProfitUnit = 'rupees' | 'percent'

function stored(): ProfitUnit {
  try {
    return localStorage.getItem(STORED) === 'percent' ? 'percent' : 'rupees'
  } catch {
    return 'rupees'
  }
}

function keep(unit: ProfitUnit) {
  try {
    if (unit === 'rupees') {
      localStorage.removeItem(STORED)
    } else {
      localStorage.setItem(STORED, unit)
    }
  } catch {
    return
  }
}

export function useProfitUnit() {
  const [unit, setUnit] = useState(stored)
  function choose(next: ProfitUnit) {
    setUnit(next)
    keep(next)
  }
  return [unit, choose] as const
}
