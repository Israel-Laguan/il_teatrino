import { Box3, Color, DirectionalLight, HemisphereLight, LoadingManager, Mesh, type Object3D, PerspectiveCamera, Scene, SkinnedMesh, Texture, TextureLoader, Vector3, WebGLRenderer } from 'three'
import { OrbitControls } from 'three/addons/controls/OrbitControls.js'
import { MeshoptDecoder } from 'three/addons/libs/meshopt_decoder.module.js'
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js'
import type { KTX2Loader } from 'three/addons/loaders/KTX2Loader.js'
import type { Files } from './job'

/** Three.js frees none of this by itself. */
function dispose(model: Object3D) {
  model.traverse(node => {
    if (!(node instanceof Mesh)) return
    if (node instanceof SkinnedMesh) node.skeleton.dispose()
    node.geometry.dispose()
    for (const material of [node.material].flat()) {
      for (const value of Object.values(material)) {
        if (!(value instanceof Texture)) continue
        value.dispose()
        if (value.image instanceof ImageBitmap) value.image.close()
      }
      material.dispose()
    }
  })
  model.removeFromParent()
}

export class Preview {
  #canvas: HTMLCanvasElement
  #renderer?: WebGLRenderer
  #scene = new Scene()
  #camera = new PerspectiveCamera(35, 4 / 3)
  #controls: OrbitControls
  #model?: Object3D
  #wanted = 0

  constructor(canvas: HTMLCanvasElement) {
    this.#canvas = canvas
    this.#scene.background = new Color('#59616e')
    const sun = new DirectionalLight('#ffffff', 2.5)
    sun.position.set(1, 2, 2)
    this.#scene.add(new HemisphereLight('#ffffff', '#777777', 2), sun)
    this.#controls = new OrbitControls(this.#camera, canvas)
    this.#controls.listenToKeyEvents(canvas)
    this.#controls.addEventListener('change', () => this.#draw())
    new ResizeObserver(() => this.#draw()).observe(canvas)
  }

  clear() {
    this.#wanted++
    if (this.#model) dispose(this.#model)
    this.#model = undefined
    this.#draw()
  }

  /** Returns a note for the reader if something cannot be shown. The files themselves are never changed. */
  async show([model, ...others]: Files): Promise<string> {
    this.clear()
    const wanted = this.#wanted
    const manager = new LoadingManager()
    const blobs = new Map(others.map(([name, bytes]) => [name, URL.createObjectURL(new Blob([bytes]))]))
    const missing = new Set<string>()
    manager.setURLModifier(url => /^(blob|data):/.test(url) ? url : blobs.get(decodeURIComponent(url).replace(/^(\.\/)+/, '')) ?? 'data:,')
    manager.onError = url => missing.add(url)
    try {
      this.#renderer ??= new WebGLRenderer({ canvas: this.#canvas, antialias: true })
      const [name, bytes] = model!
      const isText = name.toLowerCase().endsWith('.gltf')
      // The plain loader cannot read KTX2 either, but then only the texture is missing. Without a loader, a model that requires KTX2 is refused.
      const loader = new GLTFLoader(manager).setMeshoptDecoder(MeshoptDecoder).setKTX2Loader(new TextureLoader(manager) as unknown as KTX2Loader)
      const { scene } = await loader.parseAsync(isText ? new TextDecoder().decode(bytes) : bytes.buffer, '')
      if (wanted !== this.#wanted) {
        dispose(scene)
        return ''
      }
      this.#model = scene
      this.#scene.add(scene)
      this.#frame(scene)
      return missing.size ? 'This preview cannot show some textures, such as KTX2. The file itself keeps them.' : ''
    } catch (error) {
      return `This model has no preview: ${error instanceof Error ? error.message : error}`
    } finally {
      for (const url of blobs.values()) URL.revokeObjectURL(url)
    }
  }

  #frame(scene: Object3D) {
    const box = new Box3().setFromObject(scene, true)
    const [center, size] = [box.getCenter(new Vector3()), box.getSize(new Vector3()).length() || 1]
    this.#controls.target.copy(center)
    this.#camera.position.copy(center).add(new Vector3(.25, .1, 1).multiplyScalar(size * 1.6))
    this.#camera.near = size / 100
    this.#camera.far = size * 20
    this.#controls.update()
    this.#draw()
  }

  #draw() {
    const { clientWidth: width, clientHeight: height } = this.#canvas
    if (!this.#renderer || !width || !height) return
    this.#renderer.setPixelRatio(devicePixelRatio)
    this.#renderer.setSize(width, height, false)
    this.#camera.aspect = width / height
    this.#camera.updateProjectionMatrix()
    this.#renderer.render(this.#scene, this.#camera)
  }
}
