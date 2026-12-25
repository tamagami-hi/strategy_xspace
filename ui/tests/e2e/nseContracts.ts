import { mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { gzipSync } from 'node:zlib'

const HEADER = readFileSync(new URL('../../../tests/fixtures/lot_days/NSE_FO_contract_29102026.csv', import.meta.url), 'utf8').split('\n')[0]
const SECONDS_BEFORE_1980 = 315_532_800
const EXPIRY_HOUR = 'T14:30:00Z'
const FIRST_ID = 60_000

type Contract = readonly [kind: string, symbol: string, expiry: string, lot: number]

function contracts(infyLot: number): readonly Contract[] {
  return [
    ['OPTIDX', 'NIFTY', '2026-11-03', 65],
    ['FUTIDX', 'NIFTY', '2026-11-24', 65],
    ['FUTSTK', 'INFY', '2026-11-24', infyLot],
    ['OPTSTK', 'INFY', '2026-11-24', infyLot],
  ]
}

function contractRow([kind, symbol, expiry, lot]: Contract, at: number) {
  const cells = HEADER.split(',').map(() => '')
  cells[0] = String(FIRST_ID + at)
  cells[2] = kind
  cells[3] = symbol
  cells[4] = String(Date.parse(`${expiry}${EXPIRY_HOUR}`) / 1000 - SECONDS_BEFORE_1980)
  cells[8] = String(lot)
  cells[9] = String(lot)
  return cells.join(',')
}

export function nseContracts(day: string, infyLot: number) {
  const text = [HEADER, ...contracts(infyLot).map(contractRow), ''].join('\n')
  return { file: `NSE_FO_contract_${day.split('-').reverse().join('')}.csv.gz`, bytes: gzipSync(text) }
}

export function storeNseContracts(spanFolder: string, day: string, infyLot: number) {
  const { file, bytes } = nseContracts(day, infyLot)
  const folder = join(spanFolder, 'nse', day)
  mkdirSync(folder, { recursive: true })
  writeFileSync(join(folder, file), bytes)
}
