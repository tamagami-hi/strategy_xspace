import { useLocation } from '@tanstack/react-router'
import { useEffect, useLayoutEffect } from 'react'
import { readKept, useKept, writeKept } from './kept'

const ADDRESSES = 'shell:addresses'

export type Addresses = Readonly<Record<string, Readonly<Record<string, unknown>>>>

function kept(): Addresses {
  return readKept<Addresses>(ADDRESSES) ?? {}
}

export function useAddressKeeper() {
  const { pathname, search } = useLocation()
  useLayoutEffect(() => {
    writeKept<Addresses>(ADDRESSES, { ...kept(), [pathname]: search })
  }, [pathname, search])
}

export function useKeptAddresses(): Addresses {
  const [addresses] = useKept<Addresses>(ADDRESSES, {})
  return addresses ?? {}
}

export function useForgetAddress() {
  const { pathname } = useLocation()
  useEffect(() => {
    writeKept<Addresses>(ADDRESSES, Object.fromEntries(Object.entries(kept()).filter(([path]) => path !== pathname)))
  }, [pathname])
}
