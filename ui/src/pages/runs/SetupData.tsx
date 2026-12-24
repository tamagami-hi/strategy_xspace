import type { SetupSpec } from '../../api/types/runs'
import { CandleFields } from './DataFields'
import { timeframeOf } from './dataChoice'
import { candleNote } from './dataGroups'
import { DataGroups, DataSection } from './DataSection'
import { FillFields } from './FillFields'
import { ArchiveFacts, CandleFacts } from './RangeFacts'
import { RangeSection } from './SetupParts'
import type { useSetup } from './useSetup'

type Setup = ReturnType<typeof useSetup>

export function SetupData({ setup, spec, withBoth }: { setup: Setup; spec: SetupSpec; withBoth: boolean }) {
  const { form, onChange, range } = setup
  const choice = { offer: setup.offer, data: setup.data, oneMinuteOnly: setup.oneMinuteOnly, withBoth, fills: setup.fills }
  const untrusted = { includeUntrusted: form.includeUntrusted, onInclude: (includeUntrusted: boolean) => onChange({ includeUntrusted }) }
  const archive = <ArchiveFacts spec={spec} range={range} found={setup.found} {...untrusted} />
  const seconds = (
    <>
      {archive}
      <FillFields fill={form} onChange={onChange} />
    </>
  )
  const minutes = (
    <>
      <CandleFacts spec={spec} range={range} timeframe={timeframeOf(form, setup.oneMinuteOnly)} />
      <CandleFields form={form} onChange={onChange} choice={choice} note={candleNote(setup.data)} />
    </>
  )
  return (
    <>
      <DataSection choice={choice} otherDays={form.otherDays} onChange={onChange} aside={setup.offer.seconds !== null && archive} />
      <RangeSection form={form} onChange={onChange} range={range} />
      <DataGroups groups={setup.groups} sectioned seconds={seconds} minutes={minutes} />
    </>
  )
}
