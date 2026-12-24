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
const isPart = (path: string) => /\.(bin|png|jpe?g|webp|ktx2)$/i.test(path)
const megabytes = (parts: Files) => `${(parts.reduce((sum, [, bytes]) => sum + bytes.length, 0) / 1e6).toFixed(2)} MB`

/** Everything in the last selection, by path. */
let chosen = new Map<string, File>()
let source: Files = []
/** The actor made from `source`, which optimizing then uses. */
let actor: Files | undefined
let links: string[] = []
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
  links.forEach(url => URL.revokeObjectURL(url))
  links = []
  result.hidden = true
  text('after-report', '')
  text('after-note', 'Nothing converted yet.')
  views.after.clear()
}

function choose(input: HTMLInputElement) {
  chosen = new Map([...input.files ?? []].map(file => [file.webkitRelativePath || file.name, file]))
  const paths = [...chosen.keys()].filter(isModel).sort()
  model.replaceChildren(...paths.map(path => new Option(path, path)))
  models.hidden = paths.length < 2
  if (paths.length) void open()
  else if (chosen.size) void attempt('Looking for a model…', () => Promise.reject(new Error('There is no GLB or glTF file in this selection.')))
}

function open() {
  source = []
  actor = undefined
  forgetResult()
  views.before.clear()
  work.hidden = true
  return attempt('Reading the model…', async current => {
    const directory = model.value.slice(0, model.value.lastIndexOf('/') + 1)
    // shortcut: every image below the model's folder is read, name the needed files in the module when folders get large
    const beside = [...chosen.keys()].filter(path => path !== model.value && path.startsWith(directory) && isPart(path))
    const read: Files = await Promise.all([model.value, ...beside].map(async (path): Promise<Files[0]> => [path.slice(directory.length), new Uint8Array(await chosen.get(path)!.arrayBuffer())]))
    if (!current()) return ''
    const opened = await run(read, { kind: 'open' })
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
    text('before-note', await views.before.show(read))
    if (opened.refused) throw new Error(opened.refused)
    if (current()) source = read
    return `Opened ${model.value}, ${megabytes(read.slice(0, 1))}.`
  })
}

async function show(converted: Converted, done: string) {
  forgetResult()
  text('summary', converted.summary)
  text('after-report', converted.after_summary)
  const items = (id: string, children: (string | Node)[]) => element(id, HTMLUListElement).replaceChildren(...children.map(child => {
    const item = document.createElement('li')
    item.append(child)
    return item
  }))
  items('losses', converted.lossy?.length ? converted.lossy : [converted.lossy ? 'Nothing.' : 'Nothing is reduced. The summary lists what was unpacked and how exact each clip is.'])
  items('downloads', converted.files.map(([name, bytes]) => {
    const link = document.createElement('a')
    link.href = URL.createObjectURL(new Blob([bytes]))
    links.push(link.href)
    link.download = name.slice(name.lastIndexOf('/') + 1)
    link.textContent = `Download ${name} (${(bytes.length / 1e6).toFixed(2)} MB)`
    return link
  }))
  result.hidden = false
  text('after-note', await views.after.show(converted.files))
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
    return show(converted, 'Converted. Check the joints and the preview.')
  })
})

optimize.addEventListener('submit', event => {
  event.preventDefault()
  void attempt('Optimizing…', async current => {
    const input = actor ?? source
    const converted = await run(input, { kind: 'optimize', profile: profile.value, simplify: simplify.checked })
    return current() ? show(converted, `Optimized, ${megabytes(input)} to ${megabytes(converted.files)}.`) : ''
  })
})
