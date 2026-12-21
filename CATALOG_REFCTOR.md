# Catalog System Refactoring

## Problem
The hardcoded `canonical_catalog()` function was growing with every new model added for tests and tutorials. This was not sustainable as the vector would continue to grow indefinitely.

## Solution
Refactored the catalog system to support dynamic model discovery while maintaining backward compatibility.

## Changes

### 1. `CatalogEntry` now uses `String` fields
- Changed from `&'static str` to `String` for all fields
- Enables creating entries from arbitrary paths at runtime
- Backward compatible: `String` automatically derefs to `&str` for comparisons

### 2. New `DynamicCatalog` struct
A runtime-extensible catalog that supports:
- Initialization with built-in, minimal, or custom entries
- Adding/removing entries dynamically
- Lookup by ID or path
- Access to default (mannequin) entry

```rust
// Start with just mannequin
let mut catalog = DynamicCatalog::new_minimal();

// Add custom models
catalog.add_from_path("models/custom/my_model.glb");

// Or add with custom metadata
catalog.add_entry(CatalogEntry {
    id: "custom_id".to_string(),
    label: "Custom Model".to_string(),
    category: "custom".to_string(),
    archetype: "adult".to_string(),
    path: "models/custom/model.glb".to_string(),
});

// Get default (mannequin)
if let Some(default) = catalog.default_entry() {
    println!("Default model: {}", default.id);
}
```

### 3. Model Discovery Functions

#### Check if a model has il_teatrino metadata
```rust
// From raw JSON extras
let is_optimized = has_il_teatrino_extras(&glb_extras_json_string);

// From Bevy GLTF types (using the trait)
let is_optimized = scene_extras.is_il_teatrino_optimized();
let is_optimized = node_extras.is_il_teatrino_optimized();
```

#### Create entries from paths
```rust
// Create a catalog entry from a path (auto-generates ID from filename)
let entry = CatalogEntry::from_path("models/custom/character.glb");
// entry.id == "character"
```

### 4. Alternative Catalog Functions

- `canonical_catalog()` - Full built-in catalog (25 entries, unchanged for backward compatibility)
- `default_catalog()` - Only mannequin (1 entry)
- `minimal_catalog()` - Mannequin + essential lifecycle archetypes (5 entries)

## Backward Compatibility

All existing code continues to work:
- `canonical_catalog()` returns the same entries (now with `String` fields)
- All path resolution functions (`package_lod_path_for`, `garment_path_for`, etc.) work unchanged
- Comparisons like `entry.id == DEFAULT_BASE_MESH` work due to `String` deref coercion

## Migration Guide

### For New Models
Instead of modifying `canonical_catalog()`:

```rust
// Create a dynamic catalog
let mut catalog = DynamicCatalog::new();

// Add your new model
catalog.add_from_path("models/new_model.glb");

// Use it in your application
if let Some(entry) = catalog.get_by_id("new_model") {
    let path = package_lod_path_for(&entry.id, "lowpoly", 0);
    // Load the model...
}
```

### For Runtime Discovery
Check if a loaded model is il_teatrino compatible:

```rust
// When loading a model
let handle: Handle<Gltf> = asset_server.load("models/custom/model.glb");

// Later, when the asset is loaded
if let Some(gltf) = gltf_assets.get(&handle) {
    // Check scene extras
    for scene in &gltf.scenes {
        if scene.extras.is_il_teatrino_optimized() {
            // This model can be used with il_teatrino!
            break;
        }
    }
}
```

## Testing

The existing test `catalog_defaults_to_mannequin_and_remaps_garments` continues to work:
- `cat.len()` still returns 25
- `cat[0].id == DEFAULT_BASE_MESH` still works (String == &str comparison)
- All path resolution assertions pass

## Benefits

1. **Mannequin is explicitly the default** - First in all catalogs, accessible via `default_entry()`
2. **No more hardcoded catalog growth** - New models can be added dynamically
3. **Runtime validation** - Can check if any model has il_teatrino metadata before use
4. **Flexibility** - Supports both static (built-in) and dynamic (discovered) models
5. **Backward compatible** - Existing code continues to work without changes

## Future Improvements

- Add filesystem scanning to auto-discover models with il_teatrino metadata
- Add serialization/deserialization for DynamicCatalog
- Add category and archetype inference from model metadata
