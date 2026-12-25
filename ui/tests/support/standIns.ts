export const LOT =
  'Stand-in lot size: NIFTY options 65, really from the contract expiring 2026-08-05, used for contracts expiring 2026-07-28 to 2026-08-04'
export const CHARGES =
  'Stand-in charges: NIFTY, NSE index options, really from 2026-08-03, used for the days 2026-07-27 to 2026-07-31: STT 0.15% (sell), GST 18%'
export const NO_LOT =
  'No lot size for VEDL futures, contracts expiring 2019-01-31 to 2026-04-28: the first one entered, from the contract expiring 2026-05-26, cannot be carried back over its demerger of 2026-04-30, so every day that trades one of them is left out too'

export function asked(version: number, range: string, mode: string) {
  return `GET /api/v1/strategies/s1/versions/${version}/stand-ins?${range}&data_mode=${mode}`
}
