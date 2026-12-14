import { createServer } from 'node:http'

const COLUMNS = 'EXCH_ID,SEGMENT,INSTRUMENT,UNDERLYING_SYMBOL,SERIES,LOT_SIZE,SM_EXPIRY_DATE'
const ROWS = [
  'NSE,D,OPTIDX,NIFTY,,65,2027-01-26',
  'NSE,D,FUTIDX,NIFTY,,65,2027-01-26',
  'NSE,D,FUTSTK,RELIANCE,,500,2027-01-26',
  'NSE,D,OPTSTK,RELIANCE,,500,2027-01-26',
  'NSE,E,EQUITY,RELIANCE,EQ,1,',
]
const FILE = [COLUMNS, ...ROWS, ''].join('\n')
const OK = 200
const CHANGED = 204

let status = OK

const server = createServer((request, response) => {
  if (request.method === 'PUT') {
    status = Number(request.url?.slice(1))
    response.writeHead(CHANGED).end()
    return
  }
  response.writeHead(status, { 'content-type': 'text/csv' }).end(status === OK ? FILE : 'the end-to-end master refused')
})

server.listen(Number(new URL(process.env.SSP_LOT_MASTER_URL).port), '127.0.0.1')
