export type Engine = 'wasm' | 'typescript' | 'none'
export type Step = 'inspect' | 'canonicalize' | 'lossless' | 'midground'
export type Files = [name: string, bytes: Uint8Array<ArrayBuffer>][]
/** The model is the first file. */
export type Job = { files: Files, step: Step, runs: number }
export type Result = { ms: number[], bytes: number, output?: Uint8Array<ArrayBuffer> }

/** The first call also loads the code and is not counted. */
export async function repeat(runs: number, call: () => Promise<Uint8Array<ArrayBuffer>> | Uint8Array<ArrayBuffer>): Promise<Result> {
  const ms = []
  let output = await call()
  for (let i = 0; i < runs; i++) {
    const start = performance.now()
    output = await call()
    ms.push(performance.now() - start)
  }
  return { ms, bytes: output.byteLength, output }
}
