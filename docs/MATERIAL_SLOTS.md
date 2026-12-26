# Material slots

Add the reflected `MaterialSlots` component to a placement root. Give each material a name in the glTF file. The same component works on sets, props and characters. A standalone Bevy mesh can carry `GltfMaterialName` directly. Names are case sensitive.

For example, this component value uses green paint in all shots, and the command below a weathered texture for the night cut.

```json
{
  "slots": {"Paint": "#358252"}
}
```

The value for the night belongs to the [cut](CUTS.md). Older scenes keep it here, in a map named `cuts`, until the editor opens them.

With the component on the named root, use Jackdaw's `call_operator` to make a history entry.

```json
{"id":"il_teatrino.material.set_slot","history":true,"params":{"entity":"Car","slot":"Paint","cut":"night","value":"textures/weathered.png"}}
```

Omit `entity` for a single selected root. Omit `cut` for the placement default. Pass an empty value to remove one entry. Undo and redo restore the authored component. A respawned primitive resolves its current appearance from the root.

## Resolution

The nearest placement uses its cut entry, then its default. A `CorePlacementBinding` also reads the evaluated placement override, assembly variant and asset default in that order, when available. The scene manifest loader supplies placements. Assembly and asset defaults also require a populated core library. Wardrobe edits and legacy clothing tints remain fallbacks, even if the wardrobe sits below the placement root. A nested placement starts a separate lookup. Legacy clothing leaves textured originals intact.

A hex value replaces the base colour and clears the base texture. An asset path replaces the base texture with a white multiplier. Use project asset paths without parent traversal. Replacement textures are read as sRGB colour and repeat outside 0 to 1. The source's alpha, normal map, roughness and UV transform stay intact. A cut-out or blended material keeps its texture under a hex value and is tinted instead, because its texture holds the transparency. The original handle is retained on the primitive until the override clears or the source changes. When the source material changes in place, the override is reapplied to the updated material. Capture waits for replacement textures on participating meshes and includes their asset digests in the sample record. Hidden meshes and actors from another cut do not block the shot.
