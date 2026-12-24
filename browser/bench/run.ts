/**
 * Compare the WASM module with glTF-Transform in Chrome: npm run bench -- NAME=MODEL.glb ...
 * Files beside a model are found through its image names. Results go to dist/bench.json.
 */
import { spawn } from 'node:child_process'
import { createHash } from 'node:crypto'
import { existsSync, readFileSync, readdirSync, rmSync, writeFileSync, mkdtempSync } from 'node:fs'
import { createServer } from 'node:http'
import { tmpdir } from 'node:os'
import { basename, dirname, extname, join } from 'node:path'
import { gzipSync } from 'node:zlib'
import type { Engine, Step } from './job'

const RUNS = 5
const pages = join(import.meta.dirname, '../../dist/bench')
const models = process.argv.slice(2).map(argument => argument.split('=') as [string, string])
const types: Record<string, string> = { '.html': 'text/html', '.js': 'text/javascript', '.wasm': 'application/wasm' }

const sha = (bytes: Uint8Array) => createHash('sha256').update(bytes).digest('hex')
const json = (glb: Buffer) => JSON.parse(glb.subarray(20, 20 + glb.readUInt32LE(12)).toString())

let folder = ''
let output: Buffer | undefined
let finish: (result: unknown) => void = () => {}
const server = createServer(async (request, response) => {
  const path = decodeURIComponent(new URL(request.url!, 'http://localhost').pathname)
  if (request.method === 'POST') {
    const body = Buffer.concat(await Array.fromAsync(request))
    if (path === '/output') output = body
    else finish(JSON.parse(body.toString()))
    return response.end()
  }
  const file = path.startsWith('/model/') ? join(folder, path.slice('/model/'.length)) : join(pages, path)
  if (path.split('/').includes('..') || !existsSync(file)) return response.writeHead(404).end()
  response.writeHead(200, { 'content-type': types[extname(file)] ?? 'application/octet-stream' }).end(readFileSync(file))
})
await new Promise<void>(ready => server.listen(0, '127.0.0.1', ready))
const { port } = server.address() as { port: number }

const field = (pid: number, name: string) => Number(new RegExp(`${name}:\\s+(\\d+)`).exec(readFileSync(`/proc/${pid}/status`, 'utf8'))?.[1] ?? 0)

/** Highest resident memory of the page's process, in MiB. Chrome runs workers in it. */
function peak(chrome: number) {
  const below = (pid: number): boolean => pid > 1 && (pid === chrome || below(field(pid, 'PPid')))
  const pages = readdirSync('/proc').filter(n => /^\d+$/.test(n)).map(Number).filter(pid => {
    try {
      return readFileSync(`/proc/${pid}/cmdline`, 'utf8').includes('--type=renderer') && below(pid)
    } catch {
      return false // It has ended.
    }
  })
  if (!pages.length) throw new Error('Chrome has no page process')
  return Math.max(...pages.map(pid => field(pid, 'VmHWM'))) / 1024
}

async function measure(engine: Engine, step: Step, files: string[]) {
  const profile = mkdtempSync(join(tmpdir(), 'il-teatrino-bench-'))
  const query = new URLSearchParams({ engine, step, runs: String(RUNS), files: JSON.stringify(files) })
  const chrome = spawn('google-chrome', ['--headless=new', '--no-first-run', '--disable-extensions', '--disable-background-networking', '--renderer-process-limit=1', `--user-data-dir=${profile}`, `http://127.0.0.1:${port}/bench/index.html?${query}`], { stdio: 'ignore' })
  output = undefined
  const result = await Promise.race([
    new Promise(done => { finish = done }),
    new Promise(done => setTimeout(done, 120_000, { error: 'no answer after two minutes' }).unref()),
  ]) as { ms?: number[], error?: string, bytes?: number }
  const memory = peak(chrome.pid!)
  const closed = new Promise(done => chrome.once('close', done))
  chrome.kill()
  await closed
  rmSync(profile, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 })
  const { ms = [], ...rest } = result
  return { ...rest, median_ms: ms.toSorted((a, b) => a - b)[RUNS >> 1], ms, peak_mib: memory, sha256: output && sha(output) }
}

const report: Record<string, unknown> = {}
for (const [name, model] of models) {
  folder = dirname(model)
  const doc = json(readFileSync(model))
  const beside = (doc.images ?? []).flatMap((image: { uri?: string }) => image.uri && !image.uri.startsWith('data:') ? [decodeURIComponent(image.uri)] : [])
  const files = [basename(model), ...new Set<string>(beside)]
  const steps: [Engine, Step][] = [['none', 'inspect'], ['wasm', 'inspect'], ['typescript', 'inspect'], ['wasm', 'lossless'], ['typescript', 'lossless'], ['wasm', 'midground'], ['typescript', 'midground']]
  if (!JSON.stringify(doc.scenes).includes('il_teatrino')) steps.push(['wasm', 'canonicalize'])
  for (const [engine, step] of steps) {
    const result = await measure(engine, step, files)
    report[`${name} ${step} ${engine}`] = result
    console.log(name, step, engine, result.error ?? `${result.median_ms?.toFixed(0)} ms, ${result.peak_mib.toFixed(0)} MiB, ${((result.bytes ?? 0) / 1e6).toFixed(2)} MB out`)
  }
}
const assets = join(pages, 'assets')
const size = (pattern: RegExp) => readdirSync(assets).filter(f => pattern.test(f)).map(f => readFileSync(join(assets, f))).map(b => [b.length, gzipSync(b, { level: 9 }).length])
report['download, plain and gzip'] = { wasm: size(/^(wasm|il_teatrino).*\.(js|wasm)$/), typescript: size(/^typescript.*\.js$/) }
console.log(report['download, plain and gzip'])
writeFileSync(join(pages, '../bench.json'), JSON.stringify(report, null, 1))
server.close()
