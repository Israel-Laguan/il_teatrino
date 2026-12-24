import init, { Source } from '../pkg/il_teatrino_browser'
import { type Job, repeat, serve } from './job'

serve(async data => {
  await init()
  const { files: [[name, bytes], ...others], step, runs } = data as Job & { files: [Job['files'][0]] }
  return repeat(runs, () => {
    using source = new Source(name, bytes)
    for (const file of others) source.add(...file)
    if (step === 'inspect') return [new TextEncoder().encode(source.inspect())]
    using output = step === 'canonicalize' ? source.canonicalize([]) : source.optimize(step, step === 'midground')
    return output.names().map((_, i) => output.bytes(i))
  })
})
