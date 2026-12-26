import { useKeepPicture } from '../../api/queries/whatif'
import type { PictureAnswer } from '../../api/types/whatif'
import { istTime } from '../../format/time'
import { useFading } from '../../replay/Afloat'
import { hasMovedOn } from '../../whatif/useAnswer'

type Asked = Pick<PictureAnswer, 'version' | 'minute_ts'>

function whyNotKept(error: Error, { minute_ts: minute }: Asked) {
  const picture = `The picture of ${istTime(minute)}`
  return hasMovedOn(error)
    ? `${picture} is gone, because a newer one has been drawn. Press again to keep that one.`
    : `${picture} was not kept: ${error.message}.`
}

export function useKeeping(id: string, reread: () => void) {
  const { mutate, isPending, error, variables, reset } = useKeepPicture()
  const refused = error === null || variables === undefined ? null : whyNotKept(error, variables)
  useFading(refused, reset)
  return {
    isKeeping: isPending,
    refused,
    onKeep: ({ version, minute_ts }: Asked) => mutate({ id, version, minute_ts }, { onSuccess: reread }),
    forget: reset,
  }
}

export type Keeping = ReturnType<typeof useKeeping>
