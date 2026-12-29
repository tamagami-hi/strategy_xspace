import { useKept } from '../../pages/shell/kept'

export function useIsWhole() {
  return useKept('whatif:whole chain', false)
}

export function useShownStrikes<Row>(near: readonly Row[], whole: readonly Row[]) {
  const [isWhole] = useIsWhole()
  return isWhole ? whole : near
}
