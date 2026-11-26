import { type Dispatch, type SetStateAction, useCallback, useSyncExternalStore } from 'react'

type Listener = () => void

const held = new Map<string, unknown>()
const listeners = new Map<string, Set<Listener>>()
const forgetters = new Set<() => void>()
const leavers = new Set<(csrf: string) => Promise<void>>()
let keeper: string | null = null

function told(key: string) {
  for (const listener of listeners.get(key) ?? []) {
    listener()
  }
}

function heard(key: string, listener: Listener) {
  const set = listeners.get(key) ?? new Set<Listener>()
  set.add(listener)
  listeners.set(key, set)
  return () => {
    set.delete(listener)
  }
}

export function readKept<T>(key: string): T | undefined {
  return held.get(key) as T | undefined
}

export function writeKept<T>(key: string, value: T) {
  held.set(key, value)
  told(key)
}

export function dropKept(prefix: string) {
  const under = [...held.keys()].filter((key) => key === prefix || key.startsWith(`${prefix}:`))
  for (const key of under) {
    held.delete(key)
  }
  under.forEach(told)
}

export function useKept<T>(key: string, initial: T | (() => T)): [T, Dispatch<SetStateAction<T>>] {
  if (!held.has(key)) {
    held.set(key, typeof initial === 'function' ? (initial as () => T)() : initial)
  }
  const value = useSyncExternalStore(
    (listener) => heard(key, listener),
    () => held.get(key) as T,
  )
  const set = useCallback(
    (next: SetStateAction<T>) => {
      const before = held.get(key) as T
      writeKept(key, typeof next === 'function' ? (next as (before: T) => T)(before) : next)
    },
    [key],
  )
  return [value, set]
}

export function whenForgotten(forget: () => void) {
  forgetters.add(forget)
  return () => {
    forgetters.delete(forget)
  }
}

export function whenSigningOut(leave: (csrf: string) => Promise<void>) {
  leavers.add(leave)
  return () => {
    leavers.delete(leave)
  }
}

export async function signingOut(csrf: string) {
  await Promise.allSettled([...leavers].map((leave) => leave(csrf)))
}

export function forgetKept() {
  keeper = null
  for (const forget of forgetters) {
    forget()
  }
  const keys = [...held.keys()]
  held.clear()
  keys.forEach(told)
}

export function keptFor(user: string) {
  if (keeper !== null && keeper !== user) {
    forgetKept()
  }
  keeper = user
}
