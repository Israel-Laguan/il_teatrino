import { zipSync } from 'three/addons/libs/fflate.module.js'
import { type Converted, type Files, run } from './job'
import { Preview } from './preview'

function element<T extends HTMLElement>(id: string, type: new () => T): T {
  const found = document.getElementById(id)
  if (!(found instanceof type)) throw new Error(`#${id} is missing`)
  return found
}
const [files, folder] = [element('files', HTMLInputElement), element('folder', HTMLInputElement)]
const [models, model, profile, simplify] = [element('models', HTMLLabelElement), element('model', HTMLSelectElement), element('profile', HTMLSelectElement), element('simplify', HTMLInputElement)]
const [convert, optimize] = [element('convert', HTMLFormElement), element('optimize', HTMLFormElement)]
const [status, error] = [element('status', HTMLParagraphElement), element('error', HTMLParagraphElement)]
const [work, result, controls] = [element('work', HTMLDivElement), element('result', HTMLElement), element('controls', HTMLDivElement)]
const text = (id: string, value: string) => { element(id, HTMLElement).textContent = value }
const views = { before: new Preview(element('before-view', HTMLCanvasElement)), after: new Preview(element('after-view', HTMLCanvasElement)) }

const isModel = (path: string) => /\.(glb|gltf)$/i.test(path)
const megabytes = (parts: Files) => `${(parts.reduce((sum, [, bytes]) => sum + bytes.length, 0) / 1e6).toFixed(2)} MB`

/** Everything in the last selection, by path. */
let chosen = new Map<string, File>()
let source: Files = []
/** The actor made from `source`, which optimizing then uses. */
let actor: Files | undefined
let link = ''
let turn = 0

/** Run one job at a time. Starting another makes the page forget this one. */
async function attempt(doing: string, job: (current: () => boolean) => Promise<string>) {
  const mine = ++turn
  const buttons = document.querySelectorAll('button')
  status.textContent = doing
  error.textContent = ''
  buttons.forEach(b => { b.disabled = true })
  try {
    const done = await job(() => mine === turn)
    if (mine === turn) status.textContent = done
  } catch (e) {
    if (mine !== turn) return
    status.textContent = 'That did not work.'
    error.textContent = e instanceof Error ? e.message : String(e)
  }
  if (mine === turn) buttons.forEach(b => { b.disabled = source.length === 0 })
}

function forgetResult() {
  URL.revokeObjectURL(link)
  result.hidden = true
  text('after-report', '')
  text('after-note', 'Nothing converted yet.')
  views.after.clear()
}

function forgetModel() {
  source = []
  actor = undefined
  forgetResult()
  views.before.clear()
  work.hidden = true
}

function choose(input: HTMLInputElement) {
  chosen = new Map([...input.files ?? []].map(file => [file.webkitRelativePath || file.name, file]))
  const paths = [...chosen.keys()].filter(isModel).sort()
  model.replaceChildren(...paths.map(path => new Option(path, path)))
  models.hidden = paths.length < 2
  if (paths.length) void open()
  else {
    forgetModel()
    void attempt('Looking for a model…', async () => {
      if (chosen.size) throw new Error('There is no GLB or glTF file in this selection.')
      return 'No model chosen.'
    })
  }
}

function open() {
  forgetModel()
  return attempt('Reading the model…', async current => {
    const directory = model.value.slice(0, model.value.lastIndexOf('/') + 1)
    const beside = new Map([...chosen].filter(([path]) => path.startsWith(directory)).map(([path, file]) => [path.slice(directory.length), file]))
    const name = model.value.slice(directory.length)
    const bytes = new Uint8Array(await beside.get(name)!.arrayBuffer())
    if (!current()) return ''
    const opened = await run([[name, bytes]], { kind: 'open', beside })
    if (!current()) return ''
    text('before-report', opened.summary)
    controls.replaceChildren(...opened.controls.map(control => {
      const select = document.createElement('select')
      select.name = control
      select.append(new Option('Automatic', ''), ...opened.joints.map(j => new Option(j.label, `#${j.node}`)))
      const label = document.createElement('label')
      label.append(control, select)
      return label
    }))
    text('optimize-source', 'Uses the chosen model. Convert it first to make the actor smaller.')
    work.hidden = false
    const note = await views.before.show(opened.files)
    if (!current()) return ''
    text('before-note', note)
    if (opened.refused) throw new Error(opened.refused)
    source = opened.files
    return `Opened ${model.value}, ${megabytes(source)}.`
  })
}

/** One file downloads as it is. A model with files beside it becomes a ZIP, which keeps their folders. */
function download(files: Files): HTMLAnchorElement {
  const [[name, bytes]] = files as [Files[0]]
  const single = files.length === 1
  // Textures are already compressed.
  const data = single ? bytes : zipSync(Object.fromEntries(files), { level: 0 }) as Uint8Array<ArrayBuffer>
  const anchor = document.createElement('a')
  anchor.href = link = URL.createObjectURL(new Blob([data]))
  anchor.download = single ? name : name.replace(/glb$/, 'zip')
  anchor.textContent = `Download ${anchor.download} (${(data.length / 1e6).toFixed(2)} MB)`
  return anchor
}

async function show(converted: Converted, done: string, current: () => boolean) {
  forgetResult()
  text('summary', converted.summary)
  text('after-report', converted.after_summary)
  const lost = converted.lossy?.length ? converted.lossy : [converted.lossy ? 'Nothing.' : 'Nothing is reduced. The summary lists what was unpacked and how exact each clip is.']
  element('losses', HTMLUListElement).replaceChildren(...lost.map(loss => {
    const item = document.createElement('li')
    item.textContent = loss
    return item
  }))
  element('download', HTMLParagraphElement).replaceChildren(download(converted.files))
  result.hidden = false
  const note = await views.after.show(converted.files)
  if (current()) text('after-note', note)
  return done
}

files.addEventListener('change', () => { folder.value = ''; choose(files) })
folder.addEventListener('change', () => { files.value = ''; choose(folder) })
model.addEventListener('change', () => void open())
profile.addEventListener('change', () => {
  simplify.disabled = profile.value === 'lossless'
  simplify.checked &&= !simplify.disabled
})

convert.addEventListener('submit', event => {
  event.preventDefault()
  void attempt('Converting…', async current => {
    const map = [...new FormData(convert)].filter(([, node]) => node).map(([control, node]) => `${control}=${node}`)
    const converted = await run(source, { kind: 'canonicalize', map }).catch((e: Error) => {
      throw new Error(`${e.message}\n\nOn this page, choose the joints under “Joint of each control” instead of using --map.`)
    })
    if (!current()) return ''
    actor = converted.files
    for (const { control, label } of converted.joints ?? []) {
      const automatic = convert.querySelector<HTMLOptionElement>(`select[name="${control}"] option`)
      if (automatic?.selected) automatic.textContent = `Automatic: ${label}`
    }
    text('optimize-source', 'Uses the converted actor.')
    return show(converted, 'Converted. Check the joints and the preview.', current)
  })
})

optimize.addEventListener('submit', event => {
  event.preventDefault()
  void attempt('Optimizing…', async current => {
    const input = actor ?? source
    const converted = await run(input, { kind: 'optimize', profile: profile.value, simplify: simplify.checked })
    return current() ? show(converted, `Optimized, ${megabytes(input)} to ${megabytes(converted.files)}.`, current) : ''
  })
})
