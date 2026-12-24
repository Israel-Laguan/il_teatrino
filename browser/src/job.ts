/** Names are relative to the model, which is the first file. */
export type Files = [name: string, bytes: Uint8Array<ArrayBuffer>][]
export type Job = { kind: 'open' } | { kind: 'canonicalize', map: string[] } | { kind: 'optimize', profile: string, simplify: boolean }

export type Opened = { summary: string, controls: string[], joints: { node: number, label: string }[], refused?: string }
export type Converted = { summary: string, after_summary: string, files: Files, joints?: { control: string, label: string }[], lossy?: string[] }
export type Reply<T> = { value: T } | { error: string }

/**
 * Every job gets a new worker. The memory of a WASM module never shrinks, and a module that crashed cannot be used again.
 * Starting a job ends the one before it.
 */
let worker: Worker | undefined

export function run(files: Files, job: { kind: 'open' }): Promise<Opened>
export function run(files: Files, job: Job): Promise<Converted>
export function run(files: Files, job: Job): Promise<Opened | Converted> {
  worker?.terminate()
  const current = worker = new Worker(new URL('./worker.ts', import.meta.url), { type: 'module' })
  return new Promise((resolve, reject) => {
    current.onmessage = ({ data }: MessageEvent<Reply<Opened | Converted>>) => {
      current.terminate()
      if ('error' in data) reject(new Error(data.error))
      else resolve(data.value)
    }
    current.onerror = () => reject(new Error('The tools could not be loaded. Reload the page.'))
    current.postMessage({ files, job })
  })
}
