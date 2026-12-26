import type { PictureAnswer, WhatIfState } from '../api/types/whatif'

function isDrawnAt(live: WhatIfState | null): live is WhatIfState & { minute_ts: number } {
  return live !== null && live.minute_ts !== null && live.refused === null
}

export function versionToAsk(live: WhatIfState | null) {
  return isDrawnAt(live) ? live.version : null
}

export function standingPicture(picture: PictureAnswer | null, live: WhatIfState | null) {
  return picture !== null && isDrawnAt(live) && picture.minute_ts <= live.minute_ts ? picture : null
}
