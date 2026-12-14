import { createHash } from 'node:crypto'
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { gzipSync, zstdCompressSync } from 'node:zlib'

const DAY = '2026-10-28'
const CREATED = '202610272225'
const ZIPPED = '2026-10-27T22:26'
const EXPIRY = '20261103'
const EXPIRY_TEXT = '03-NOV-2026'
const STRIKES = Array.from({ length: 11 }, (_, at) => 24_750 + at * 50)
const SCENARIOS = 16
const WORST = { CE: 10, PE: 12 }

const losses = (worst) =>
  Array.from({ length: SCENARIOS }, (_, at) => `<a>${at === worst ? '-100.00' : '0.00'}</a>`).join('')
const option = (strike, side) =>
  `<opt><o>${side[0]}</o><k>${strike}.00</k><p>10.00</p><ra><r>1</r>${losses(WORST[side])}<d>0.0000</d></ra></opt>`
const contracts = STRIKES.flatMap((strike) => ['CE', 'PE'].map((side) => [strike, side]))

const span = [
  `<spanFile><fileFormat>4.00</fileFormat><created>${CREATED}</created>`,
  `<pointInTime><date>${DAY.replaceAll('-', '')}</date><isSetl>0</isSetl><clearingOrg><exchange>`,
  '<phyPf><pfCode>NIFTY</pfCode><cvf>1.00</cvf><phy><p>25000.000000</p><cvf>1.00</cvf>',
  `<sc>1.00</sc><ra><r>1</r>${losses(SCENARIOS)}<d>1.0000</d></ra></phy></phyPf>`,
  `<oopPf><pfCode>NIFTY</pfCode><cvf>1.00</cvf><series><pe>${EXPIRY}</pe><cvf>1.00</cvf>`,
  `<sc>1.00</sc>${contracts.map(([strike, side]) => option(strike, side)).join('')}</series></oopPf></exchange>`,
  `<ccDef><cc>NIFTY</cc><scanTiers><tier><sPe>${EXPIRY}</sPe><ePe>${EXPIRY}</ePe></tier>`,
  '</scanTiers><somTiers><tier><rate><val>0</val></rate></tier></somTiers></ccDef>',
  '</clearingOrg></pointInTime></spanFile>',
].join('')
const elm = contracts.map(([strike, side]) => `OPTIDX,NIFTY,${EXPIRY_TEXT},${strike},${side},0,2\r\n`).join('')

const CONTRACTS_HEADER = readFileSync(new URL('../../../tests/fixtures/lot_days/NSE_FO_contract_29102026.csv', import.meta.url), 'utf8').split('\n')[0]
const SECONDS_BEFORE_1980 = 315_532_800
const EXPIRY_HOUR = 'T14:30:00Z'
const CONTRACTS = [
  ['OPTIDX', 'NIFTY', '2026-11-03', 65],
  ['FUTIDX', 'NIFTY', '2026-11-24', 65],
  ['FUTSTK', 'INFY', '2026-11-24', 400],
  ['OPTSTK', 'INFY', '2026-11-24', 400],
]
const contractRow = ([kind, symbol, expiry, lot], at) => {
  const cells = CONTRACTS_HEADER.split(',').map(() => '')
  cells[0] = String(60_000 + at)
  cells[2] = kind
  cells[3] = symbol
  cells[4] = String(Date.parse(`${expiry}${EXPIRY_HOUR}`) / 1000 - SECONDS_BEFORE_1980)
  cells[8] = String(lot)
  cells[9] = String(lot)
  return cells.join(',')
}
const contractFile = [CONTRACTS_HEADER, ...CONTRACTS.map(contractRow), ''].join('\n')

const files = [
  { file: `nsccl.${DAY.replaceAll('-', '')}.i1.spn.zst`, bytes: zstdCompressSync(span), zippedAt: ZIPPED },
  { file: `F_AEL_OPT_CONTRACTS_${DAY.split('-').reverse().join('')}.csv.gz`, bytes: gzipSync(elm) },
  { file: `NSE_FO_contract_${DAY.split('-').reverse().join('')}.csv.gz`, bytes: gzipSync(contractFile) },
]
const folder = join(process.argv[2], 'nse', DAY)
mkdirSync(folder, { recursive: true })
for (const { file, bytes } of files) {
  writeFileSync(join(folder, file), bytes)
}
const listed = files.map(({ file, bytes, zippedAt }) => ({
  file,
  sha256: createHash('sha256').update(bytes).digest('hex'),
  ...(zippedAt === undefined ? {} : { zippedAt }),
}))
writeFileSync(join(folder, 'manifest.json'), JSON.stringify({ date: DAY, missing: [], files: listed }))
