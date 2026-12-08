import { downloadTable5 } from './download.mjs';
import { parseOptions } from './options.mjs';
import { EXIT, runOnce } from './run.mjs';

const log = (line) => console.log(`repo-rate: ${line}`);
const warn = (line) => console.error(`repo-rate: ${line}`);

async function main() {
  const { out, file, headed } = parseOptions(process.argv.slice(2));
  const download = (request) => downloadTable5({ ...request, headed, log });
  process.exitCode = await runOnce({ out, file, download, log, warn });
}

main().catch((error) => {
  warn(error.message);
  process.exitCode = EXIT.failed;
});
