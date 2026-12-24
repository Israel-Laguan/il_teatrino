import init, { type Output, Source } from '../pkg/il_teatrino_browser'
import type { Converted, Files, Job, Opened, Reply } from './job'

const text = (error: unknown) => typeof error === 'string' ? error : `The tools stopped unexpectedly: ${error}`

function open(source: Source): Opened {
  const { summary } = JSON.parse(source.inspect())
  try {
    return { summary, ...JSON.parse(source.joints()) }
  } catch (error) {
    // The report explains a file that cannot be converted.
    return { summary, controls: [], joints: [], refused: text(error) }
  }
}

function converted(output: Output): Converted {
  // The model comes last there and first here.
  const files = output.names().map((name, i): Files[0] => [name, output.bytes(i) as Uint8Array<ArrayBuffer>]).reverse()
  return { ...JSON.parse(output.report()), files }
}

self.onmessage = async ({ data: { files, job } }: MessageEvent<{ files: Files, job: Job }>) => {
  let reply: Reply<Opened | Converted>
  try {
    await init()
    const [model, ...others] = files
    const source = new Source(...model!)
    for (const file of others) source.add(...file)
    reply = { value: job.kind === 'open' ? open(source) : converted(job.kind === 'optimize' ? source.optimize(job.profile, job.simplify) : source.canonicalize(job.map)) }
  } catch (error) {
    reply = { error: text(error) }
  }
  self.postMessage(reply)
}
