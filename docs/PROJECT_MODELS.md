# Bring your own character

Load a model in Jackdaw and select the root of the scene. Il Teatrino inspects the loaded scene, then its nodes, for `extras.il_teatrino`. A compatible humanoid declares all three fields below.

```json
{
  "il_teatrino": {
    "schema": 1,
    "kind": "canonical_humanoid",
    "skeleton": "il_teatrino_humanoid_v1"
  }
}
```

The tag can be an object or a JSON string. The first supported actor tag wins. A scene-level LOD2 billboard takes priority over a humanoid on a child node. Files without a supported humanoid tag still work as ordinary Jackdaw assets, and [canonicalize](MODEL_TOOLS.md#canonicalize) can turn a skinned humanoid into an actor. The [v1 contract](CANONICAL_SKELETON_V1.md) describes slots, sockets and the rig requirements.

## Check a file

From the extension repository, run the following command with one or more local paths.

```bash
cargo run --manifest-path tools/Cargo.toml --locked --bin inspect -- /path/to/character.glb /path/to/another.gltf
```

The command reads scene 0 and the nodes reachable from it. It separates what the tag claims from what the file proves, and names missing controls, files and unsupported extensions with a fix for each. Add `--json` for the full report. Rendering and garment bind matrices need the editor. See [model tools](MODEL_TOOLS.md) for the report fields.

## Replace a model

Select a canonical actor and call `il_teatrino.canonical.set_base_mesh` with a path relative to the project's `assets/` directory. Use `entity` to target a uniquely named actor directly.

```json
{"entity": "Lead", "path": "cast/lead.glb"}
```

The operator waits for scene 0 and its dependencies to load and checks its metadata. A failed load or incompatible scene leaves the actor in place. Selecting the current compatible humanoid again preserves its wardrobe. A successful replacement clears the old garments and hand prop and keeps the actor's pose. Supply compatible garments through `set_slot` and a hand prop through `set_prop`.

## Related assets

All explicit paths start at the project’s `assets/` directory. For example, a character at `cast/lead.glb` can use a jacket at `wardrobe/jacket.glb` and a grip at `props/mug.glb`. The hair and face operators also accept a GLB or glTF path in their `style` field.

- Standalone humanoids only need the v1 tag. Omit `quality` and `lod` if the model has no generated variants.
- For [generated packages](CANONICAL_SKELETON_V1.md#6-optional-generated-bodies-and-controls), move the package as a unit. Keep the generator’s internal filenames and subfolders. Il Teatrino resolves variants, garments, accessories and textures from the loaded actor's location.
- For a multi-level package with `IlTeatrinoCharacter.avatar` set to `Lead`, put `cast/Lead.high.glb` alongside `cast/Lead.mid.glb`. Cinematic mode combines full geometry with high-resolution materials. Set `family` to the name of a sibling motion folder to resolve `walk` to `cast/<family>/walk.glb`. The [rig bindings](CANONICAL_SKELETON_V1.md#optional-rig-bindings) identify clips with an in-place variant. An explicit path such as `motion/turn.glb#Animation0` works independently of the character folder.

### Migrating older projects

Replace `mesh_id` arguments with `path`. Replace previous, next, reset and paired model calls with explicit paths. When an existing scene opens, Il Teatrino takes `IlTeatrinoWardrobe.base_mesh` from the loaded scene handle. For a missing asset, relink the file in Jackdaw and save the scene. Relinking a moved package preserves supported selections and updates generated garment, baton and skin paths. A saved LOD2 actor keeps its rig controls when its billboard matches the saved skeleton and archetype. No project catalog or model registration is required.

## Test models included in Git

The repository includes two GLBs in [tests/assets/models](../tests/assets/models). They are available for tests and tutorials. The extension does not load either model automatically.

- The [midground mannequin](../tests/assets/models/canonical/midground/il_teatrino_humanoid_v1_mg_lod0.glb) was generated with [gen_midground_v1.py](../tools/generators/gen_midground_v1.py). It declares top and bottom garment slots and embeds its skin texture.
- The [Rocketbox character](../tests/assets/models/rocketbox/v2/Female_Adult_01.low.glb) has its own face and clothes and declares no garment slots. Keep the seven KTX2 textures, [credits](../tests/assets/models/rocketbox/v2/CREDITS.md) and [MIT license](../tests/assets/models/rocketbox/v2/LICENSE-ROCKETBOX.md) beside the GLB.

Run the fixture test from the repository root with `cargo test --locked --test model_assets`. To try the characters in Jackdaw, copy the contents of `tests/assets/` into your project’s `assets/` folder. Load either GLB in Jackdaw. Other detail levels, garment packs, animation libraries and demo scenes remain external.

The Rocketbox avatar and textures come from [Microsoft Rocketbox](https://github.com/microsoft/Microsoft-Rocketbox), copyright © 2020 Microsoft. [ch-bas/rocketbox-threejs](https://github.com/ch-bas/rocketbox-threejs) converted the original avatars to glTF. The [Il Teatrino conversion pipeline](ROCKETBOX_PIPELINE.md) adapted the glTF for Bevy, added scene metadata and exported the external KTX2 textures.
