export type Engine = 'wasm' | 'typescript' | 'none'
export type Step = 'inspect' | 'canonicalize' | 'lossless' | 'midground'
export type Files = [name: string, bytes: Uint8Array<ArrayBuffer>][]
/** The model is the first file. */
export type Job = { files: Files, step: Step, runs: number }
export type Result = { ms: number[], bytes: number, output?: Uint8Array<ArrayBuffer> }

/** Answer the page's job. An error in an async handler would not reach the page by itself. */
export function serve(work: (job: Job) => Promise<Result>) {
  self.onmessage = async ({ data }: MessageEvent<Job>) => {
    self.postMessage(await work(data).catch((error: unknown) => ({ error: String(error) })))
  }
}

/** `call` returns every file that it made, the model last. The first call also loads the code and is not counted. */
export async function repeat(runs: number, call: () => Promise<Uint8Array[]> | Uint8Array[]): Promise<Result> {
  const ms = []
  let files = await call()
  for (let i = 0; i < runs; i++) {
    const start = performance.now()
    files = await call()
    ms.push(performance.now() - start)
  }
  return { ms, bytes: files.reduce((sum, file) => sum + file.byteLength, 0), output: files.at(-1) as Uint8Array<ArrayBuffer> }
}
