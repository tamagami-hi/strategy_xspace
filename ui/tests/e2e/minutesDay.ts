import { randomBytes } from 'node:crypto'
import { mkdirSync, writeFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { zstdCompressSync } from 'node:zlib'

const repository = fileURLToPath(new URL('../../../', import.meta.url))
const ARCHIVES = `${repository}.temp/e2e/fixture-app/archives`
export const MINUTES_DAY = '2026-10-27'
const EXPIRY = '2026-11-03'
const OPEN_MS = Date.parse(`${MINUTES_DAY}T09:15:00+05:30`)
const SECOND_MS = 1000
const WITHIN_A_SECOND_MS = 500
const VECTORS = 15
const LTP = 0
const VOLUME = 2
const RATE = 0.052603
const VIX = 1_234n
export const LOW = 2_450_000
export const HIGH = 2_455_000
const NEAR_LOW = 2_450_400
const NEAR_HIGH = 2_454_800

type Quote = readonly [number, number]
type Row = readonly [number, number, readonly [Quote, Quote, Quote, Quote]]

export const ROWS: readonly Row[] = [
  [0, NEAR_LOW, [[12_000, 2_000], [6_000, 1_000], [10_000, 1_000], [8_000, 500]]],
  [59, NEAR_LOW, [[12_100, 2_100], [6_100, 1_100], [10_100, 1_100], [8_100, 600]]],
  [60, NEAR_LOW, [[12_200, 2_300], [6_200, 1_150], [10_200, 1_200], [8_200, 650]]],
  [119, NEAR_HIGH, [[12_300, 2_400], [6_300, 1_300], [10_300, 1_400], [8_300, 700]]],
  [150, NEAR_HIGH, [[12_400, 2_600], [6_400, 1_350], [10_400, 1_500], [8_400, 900]]],
  [179, NEAR_LOW, [[12_500, 2_700], [6_500, 1_500], [10_500, 1_700], [8_500, 1_000]]],
  [181, NEAR_LOW, [[12_600, 2_800], [6_600, 1_600], [10_600, 1_800], [8_600, 1_100]]],
  [245, NEAR_HIGH, [[12_700, 2_900], [6_700, 1_700], [10_700, 1_900], [8_700, 1_200]]],
]

function u32(value: number) {
  const bytes = Buffer.alloc(4)
  bytes.writeUInt32LE(value)
  return bytes
}

function i64(value: bigint) {
  const bytes = Buffer.alloc(8)
  bytes.writeBigInt64LE(value)
  return bytes
}

function text(value: string) {
  return Buffer.concat([i64(BigInt(value.length)), Buffer.from(value)])
}

function side(quotes: readonly [Quote, Quote]) {
  const vectors = Array.from({ length: VECTORS }, (_, vector) => {
    const values = quotes.map(([ltp, volume]) => BigInt(vector === LTP ? ltp : vector === VOLUME ? volume : 1))
    return Buffer.concat([i64(2n), ...values.map(i64)])
  })
  return Buffer.concat(vectors)
}

function frameOf([at, spot, [lowCall, lowPut, highCall, highPut]]: Row) {
  return Buffer.concat([
    u32(1),
    i64(BigInt(OPEN_MS + at * SECOND_MS + WITHIN_A_SECOND_MS)),
    i64(BigInt(at)),
    i64(BigInt(spot)),
    i64(VIX),
    side([lowCall, highCall]),
    i64(2n),
    i64(BigInt(LOW)),
    i64(BigInt(HIGH)),
    side([lowPut, highPut]),
  ])
}

function header() {
  const rate = Buffer.alloc(8)
  rate.writeDoubleLE(RATE)
  return Buffer.concat([u32(0), u32(2), text(MINUTES_DAY), text('NIFTY'), text(EXPIRY), rate])
}

export function writeMinutesArchive(): string {
  const root = `${ARCHIVES}/${randomBytes(8).toString('hex')}`
  const folder = `${root}/INDICES/NIFTY`
  mkdirSync(folder, { recursive: true })
  const records = [header(), ...ROWS.map(frameOf)].flatMap((record) => [u32(record.length), record])
  writeFileSync(`${folder}/${MINUTES_DAY}.bin.zst`, zstdCompressSync(Buffer.concat(records)))
  return root
}
