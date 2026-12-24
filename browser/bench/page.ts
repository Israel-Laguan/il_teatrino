import type { Engine, Files, Job, Result, Step } from './job'

const query = new URLSearchParams(location.search)
const engine = query.get('engine') as Engine
const names: string[] = JSON.parse(query.get('files')!)
const load = async (name: string) => new Uint8Array(await (await fetch(`/model/${encodeURIComponent(name)}`)).arrayBuffer())
const files: Files = await Promise.all(names.map(async (name): Promise<Files[0]> => [name, await load(name)]))
const job: Job = { files, step: query.get('step') as Step, runs: Number(query.get('runs')) }

const result = await new Promise<Result | { error: string }>(done => {
  if (engine === 'none') return done({ ms: [], bytes: 0 })
  // The bundler needs each address in full.
  const worker = engine === 'wasm' ? new Worker(new URL('./wasm.ts', import.meta.url), { type: 'module' }) : new Worker(new URL('./typescript.ts', import.meta.url), { type: 'module' })
  worker.onmessage = ({ data }) => done(data)
  worker.onerror = ({ message }) => done({ error: message })
  worker.addEventListener('messageerror', () => done({ error: 'the result cannot be read' }))
  worker.postMessage(job)
})
const { output, ...numbers } = 'error' in result ? { ...result, output: undefined } : result
if (output) await fetch('/output', { method: 'POST', body: output })
await fetch('/result', { method: 'POST', body: JSON.stringify(numbers) })
