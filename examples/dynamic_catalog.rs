//! Example: Using DynamicCatalog to load custom models
//! 
//! This example demonstrates how to use the dynamic catalog system
//! to load models that aren't in the built-in catalog.

use il_teatrino::canonical::*;

fn main() {
    // Example 1: Create a minimal catalog with just mannequin
    let minimal = DynamicCatalog::new_minimal();
    println!("Minimal catalog has {} entries:", minimal.len());
    for entry in minimal.entries() {
        println!("  - {} ({})", entry.id, entry.label);
    }

    // Example 2: Create a catalog and add custom models
    let mut custom_catalog = DynamicCatalog::new_minimal();
    
    // Add a custom model by path
    custom_catalog.add_from_path("models/custom/robot.glb");
    custom_catalog.add_from_path("models/custom/alien.glb");
    
    // Add a custom model with specific metadata
    custom_catalog.add_entry(CatalogEntry {
        id: "hero".to_string(),
        label: "Hero Character".to_string(),
        category: "hero".to_string(),
        archetype: "adult".to_string(),
        path: "models/heroes/hero_v1.glb".to_string(),
    });
    
    println!("\nCustom catalog has {} entries:", custom_catalog.len());
    for entry in custom_catalog.entries() {
        println!("  - {} ({}): {}", entry.id, entry.label, entry.path);
    }

    // Example 3: Lookup entries
    if let Some(mannequin) = custom_catalog.get_by_id(DEFAULT_BASE_MESH) {
        println!("\nFound default: {} at {}", mannequin.label, mannequin.path);
    }
    
    if let Some(hero) = custom_catalog.get_by_id("hero") {
        println!("Found hero: {} at {}", hero.label, hero.path);
    }

    // Example 4: Check if a model path would create a valid entry
    let custom_entry = CatalogEntry::from_path("models/characters/warrior.glb");
    println!("\nDerived from path 'models/characters/warrior.glb':");
    println!("  ID: {}", custom_entry.id);
    println!("  Label: {}", custom_entry.label);
    println!("  Path: {}", custom_entry.path);

    // Example 5: Using with path resolution
    // These functions still work with any mesh_id, falling back to mannequin if not found
    let path = package_lod_path_for("hero", "lowpoly", 0);
    println!("\nResolved path for 'hero' (lowpoly, lod0): {}", path);
    
    // For custom models not in the built-in catalog, you can use DynamicCatalog
    // to track them and resolve paths manually
    if let Some(entry) = custom_catalog.get_by_id("hero") {
        println!("Custom hero path: {}", entry.path);
    }

    // Example 6: Check if a model has il_teatrino metadata
    // In a real application, you would load the GLTF and check its extras
    let sample_extras = r#"{"il_teatrino": {"schema": 1, "kind": "canonical_humanoid", "skeleton": "il_teatrino_humanoid_v1", "archetype": "adult"}}"#;
    let is_optimized = has_il_teatrino_extras(sample_extras);
    println!("\nSample model has il_teatrino metadata: {}", is_optimized);

    let non_optimized_extras = r#"{"other": "metadata"}"#;
    let is_optimized = has_il_teatrino_extras(non_optimized_extras);
    println!("Non-optimized model has il_teatrino metadata: {}", is_optimized);

    println!("\nAll examples completed successfully!");
}
