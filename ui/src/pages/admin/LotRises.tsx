import { lotRisesKey, meKey, useLotRises, useSend } from '../../api/queries/admin'
import type { LotRise } from '../../api/types/lotRises'
import { ReadFailure } from '../../components/ReadFailure'
import { countText } from '../../format/counts'
import { useConfirm } from './Confirm'
import { Panel } from './Panel'
import { Problems } from './Problems'
import { type Shown, risesRow, rowMark, useShownRow } from './shownRow'
import type { SplitStart } from './StockSplitForm'
import { WideTable } from './WideTable'

const TITLE = 'Lots that rose, not yet explained'
const NOT_LOOKED = "NSE's files are not looked through yet, so a lot that rose is not known."

function firstDayText({ first_day: day, earliest }: LotRise) {
  if (day === null) {
    return 'not known'
  }
  return earliest === null ? day : `${earliest} to ${day}: a file between is missing`
}

export function LotRises({
  shown,
  isBusy,
  onEnter,
}: {
  shown: Shown
  isBusy: boolean
  onEnter: (start: SplitStart) => void
}) {
  const rises = useLotRises()
  useShownRow(shown, rises.data)
  const { ask, question } = useConfirm()
  const putAway = useSend<LotRise, undefined>(
    'POST',
    () => '/api/v1/admin/lot-rises/put-away',
    ({ symbol, day }) => ({ symbol, day }),
    [lotRisesKey, meKey],
  )
  function askToPutAway(rise: LotRise) {
    ask(
      `Put away the rise of ${rise.symbol}'s lot from ${rise.was} to ${rise.lot} in NSE's file of ${rise.day}: it was no split, bonus, rights issue or demerger. This is for good: it is not told again, though a row can still be entered by hand.`,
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
                <th>First day</th>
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
                  <td>{firstDayText(rise)}</td>
                  <td>
                    <button
                      type="button"
                      aria-label={`Enter a row for ${rise.symbol} ${rise.day}`}
                      disabled={isBusy || putAway.isPending}
                      onClick={() => onEnter({ symbol: rise.symbol, first_day: rise.earliest === null ? rise.first_day : null })}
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
