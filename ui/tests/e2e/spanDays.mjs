import { createHash } from 'node:crypto'
import { mkdirSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { gzipSync, zstdCompressSync } from 'node:zlib'
import { nseContracts } from './nseContracts.ts'

const DAY = '2026-10-28'
const CREATED = '202610272225'
const ZIPPED = '2026-10-27T22:26'
const EXPIRY = '20261103'
const EXPIRY_TEXT = '03-NOV-2026'
const STRIKES = Array.from({ length: 11 }, (_, at) => 24_750 + at * 50)
const SCENARIOS = 16
const INFY_LOT = 400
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

const files = [
  { file: `nsccl.${DAY.replaceAll('-', '')}.i1.spn.zst`, bytes: zstdCompressSync(span), zippedAt: ZIPPED },
  { file: `F_AEL_OPT_CONTRACTS_${DAY.split('-').reverse().join('')}.csv.gz`, bytes: gzipSync(elm) },
  nseContracts(DAY, INFY_LOT),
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
