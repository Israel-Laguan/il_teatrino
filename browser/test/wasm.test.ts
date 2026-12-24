/** The browser module has to make exactly the files that the local commands make. */
import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { basename, dirname, join, relative } from 'node:path'
import { after, test } from 'node:test'
import { type Output, Source, initSync } from '../pkg/il_teatrino_browser.js'

const root = join(import.meta.dirname, '../..')
const mannequin = join(root, 'tests/assets/models/canonical/midground/il_teatrino_humanoid_v1_mg_lod0.glb')
const rocketbox = join(root, 'tests/assets/models/rocketbox/v2/Female_Adult_01.low.glb')
const temporary = mkdtempSync(join(tmpdir(), 'il-teatrino-'))
after(() => rmSync(temporary, { recursive: true }))
initSync({ module: readFileSync(join(import.meta.dirname, '../pkg/il_teatrino_browser_bg.wasm')) })

function source(model: string, beside: string[] = []) {
  const loaded = new Source(basename(model), readFileSync(model))
  for (const file of beside) loaded.add(file, readFileSync(join(dirname(model), file)))
  return loaded
}

const command = (name: string, ...args: string[]) =>
  execFileSync('cargo', ['+stable', 'run', '--quiet', '--locked', '--manifest-path', join(root, 'tools/Cargo.toml'), '--bin', name, '--', ...args], { encoding: 'utf8' })

function same(output: Output, directory: string) {
  const written = readdirSync(directory, { recursive: true, withFileTypes: true }).filter(f => f.isFile()).map(f => relative(directory, join(f.parentPath, f.name)))
  assert.deepEqual(output.names().sort(), written.sort())
  output.names().forEach((name, i) => assert.ok(readFileSync(join(directory, name)).equals(output.bytes(i)), `${name} differs`))
}

/** The mannequin without its tag, so that it can be converted again. */
function untagged() {
  const glb = readFileSync(mannequin)
  const end = 20 + glb.readUInt32LE(12)
  const doc = JSON.parse(glb.subarray(20, end).toString())
  for (const part of [...doc.scenes, ...doc.nodes]) delete part.extras
  const json = Buffer.from(JSON.stringify(doc))
  json.copy(glb.fill(' ', 20, end), 20)
  const file = join(temporary, 'plain.glb')
  writeFileSync(file, glb)
  return file
}

test('inspect gives the same report', () => {
  const [local] = JSON.parse(command('inspect', '--json', mannequin))
  assert.deepEqual(JSON.parse(source(mannequin).inspect()).report, local.report)
})

test('files beside a model are found by their decoded name', () => {
  const image = readFileSync(rocketbox)
  const doc = { asset: { version: '2.0' }, scenes: [{}], buffers: [{ uri: './data.buf', byteLength: 1 }], images: [{ uri: 'maps//foo%2520bar.png' }] }
  const loaded = new Source('hero.gltf', Buffer.from(JSON.stringify(doc)))
  assert.deepEqual(loaded.needs(), ['data.buf', 'maps/foo%20bar.png'])
  for (const name of loaded.needs()) loaded.add(name, image)
  assert.doesNotMatch(loaded.inspect(), /missing_resource/)
})

test('joints come from the scene that the file selects', () => {
  const doc = { asset: { version: '2.0' }, scene: 1, scenes: [{ nodes: [0] }, { nodes: [1] }], nodes: [{ name: 'Lamp' }, { name: 'Hips' }] }
  const { joints } = JSON.parse(new Source('two.gltf', Buffer.from(JSON.stringify(doc))).joints())
  assert.deepEqual(joints.map((j: { node: number }) => j.node), [1])
})

test('canonicalize writes the same bytes, also with a joint chosen by hand', () => {
  const file = untagged()
  const { controls, joints } = JSON.parse(source(file).joints())
  assert.equal(controls.length, 17)
  const head = joints.find((j: { label: string }) => j.label.includes('"head"')).node
  const map = [`head=#${head}`]
  command('canonicalize', '--map', map[0]!, '--out', temporary + '/actor', file)
  same(source(file).canonicalize(map), temporary + '/actor')
  assert.throws(() => source(file).canonicalize(['tail=#1']), e => e === 'tail=#1 is not CONTROL=NODE')
})

test('optimize writes the same bytes and copies files beside the model', () => {
  command('optimize', '--profile', 'midground', '--simplify', '--out', temporary + '/small', mannequin)
  same(source(mannequin).optimize('midground', true), temporary + '/small')

  assert.throws(() => source(rocketbox).optimize('background', false), e => /needs the file .*\.ktx2/.test(String(e)))
  const textures = readdirSync(dirname(rocketbox)).filter(f => f.endsWith('.ktx2'))
  command('optimize', '--profile', 'background', '--out', temporary + '/far', rocketbox)
  same(source(rocketbox, textures).optimize('background', false), temporary + '/far')
})
