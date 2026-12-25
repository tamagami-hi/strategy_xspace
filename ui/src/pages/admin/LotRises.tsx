import { lotRisesKey, meKey, useLotRises, useSend } from '../../api/queries/admin'
import type { LotRise } from '../../api/types/lotRises'
import { ReadFailure } from '../../components/ReadFailure'
import { countText } from '../../format/counts'
import { useConfirm } from './Confirm'
import { Panel } from './Panel'
import { Problems } from './Problems'
import { risesRow, rowMark, useShownRow } from './shownRow'
import { WideTable } from './WideTable'

const TITLE = 'Lots that rose, not yet explained'
const NOT_LOOKED = "NSE's files are not looked through yet, so a lot that rose is not known."

export function LotRises({
  shown,
  isBusy,
  onEnter,
}: {
  shown: string
  isBusy: boolean
  onEnter: (rise: LotRise) => void
}) {
  const rises = useLotRises()
  useShownRow(shown, rises.data !== undefined)
  const { ask, question } = useConfirm()
  const putAway = useSend<LotRise, undefined>(
    'POST',
    () => '/api/v1/admin/lot-rises/put-away',
    ({ symbol, day }) => ({ symbol, day }),
    [lotRisesKey, meKey],
  )
  function askToPutAway(rise: LotRise) {
    ask(
      `Put away the rise of ${rise.symbol}'s lot from ${rise.was} to ${rise.lot} in NSE's file of ${rise.day}: it was no split, bonus, rights issue or demerger. The notifications name it no more.`,
      () => putAway.mutate(rise, { onError: () => void rises.refetch() }),
    )
  }
  const items = rises.data?.items ?? []
  const isShown = items.length > 0 || rises.data?.looked === false
  return (
    <>
      <ReadFailure what="The lots that rose" query={rises} />
      <Problems error={putAway.error} />
      {isShown && (
        <Panel title={TITLE}>
          <WideTable label={TITLE} empty={rises.data?.looked === false ? NOT_LOOKED : undefined}>
            <thead>
              <tr>
                <th>NSE&apos;s file of</th>
                <th>Stock</th>
                <th>Was</th>
                <th>Now</th>
                <th />
              </tr>
            </thead>
            <tbody>
              {items.map((rise, at) => (
                <tr key={`${rise.symbol}:${rise.day}`} {...(items[at - 1]?.day === rise.day ? {} : rowMark(risesRow(rise.day), shown))}>
                  <td>{rise.day}</td>
                  <td>{rise.symbol}</td>
                  <td>{countText(rise.was)}</td>
                  <td>{countText(rise.lot)}</td>
                  <td>
                    <button
                      type="button"
                      aria-label={`Enter a row for ${rise.symbol} ${rise.day}`}
                      disabled={isBusy || putAway.isPending}
                      onClick={() => onEnter(rise)}
                    >
                      Enter a row
                    </button>
                    <button
                      type="button"
                      aria-label={`Not a split, rights issue or demerger: ${rise.symbol} ${rise.day}`}
                      disabled={isBusy || putAway.isPending}
                      onClick={() => askToPutAway(rise)}
                    >
                      Not a split, rights issue or demerger
                    </button>
                  </td>
                </tr>
              ))}
            </tbody>
          </WideTable>
        </Panel>
      )}
      {question}
    </>
  )
}
