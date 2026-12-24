import init, { Source } from '../pkg/il_teatrino_browser'
import { type Job, repeat } from './job'

self.onmessage = async ({ data }: MessageEvent<Job>) => {
  await init()
  const { files: [[name, bytes], ...others], step, runs } = data as Job & { files: [Job['files'][0]] }
  self.postMessage(await repeat(runs, () => {
    using source = new Source(name, bytes)
    for (const file of others) source.add(...file)
    if (step === 'inspect') return new TextEncoder().encode(source.inspect())
    using output = step === 'canonicalize' ? source.canonicalize([]) : source.optimize(step, step === 'midground')
    return output.bytes(output.names().length - 1) as Uint8Array<ArrayBuffer>
  }))
}
