# Tutorial: load and control a character

Il Teatrino only adds humanoid controls when the loaded glTF scene declares the supported canonical contract. The repository's mannequin is tagged for that contract.

1. Copy the contents of `tests/assets/` from an Il Teatrino checkout into your Jackdaw project's `assets/` directory. Keep the Rocketbox textures and license files beside its GLB.
2. In Jackdaw, load `models/canonical/midground/il_teatrino_humanoid_v1_mg_lod0.glb` (adjust the path if you copied the files to another folder).
3. Select the loaded scene root. The plugin detects it and adds canonical controls.
4. Use the cards under **Selected actor** in the panel. **Body, clothes and hair** has the appearance, and **Detail** the quality and LOD. Under **Pose of single joints**, the X, Y and Z sliders rotate the joint named above them, and the arrows choose another joint. One drag is one undo step. A change of model, quality or LOD is one undo step too. The sliders appear only while a rigged actor is selected, so select it again after you create a cut. **Model** says in one line what the model is, and opens to the whole report with FK core-bone coverage. Problems such as unmapped pose joints always stand below it. For detailed controls, choose the actor by its name and discover the relevant `il_teatrino.*` operator using Jackdaw MCP.
5. If you replace the base mesh, use a project-relative path such as `models/canonical/midground/il_teatrino_humanoid_v1_mg_lod0.glb`. The replacement must declare the same canonical skeleton contract.
6. After a glTF respawn or undo/redo that replaces child entities under the same root, Il Teatrino invalidates its cached `RigBindings` and rebinds pose overrides, animation players, and material slot overrides automatically.

The other included model, `models/rocketbox/v2/Female_Adult_01.low.glb`, is a regular character with face and clothing. It has no garment slots. More model-layout and metadata details are in [Project models](../PROJECT_MODELS.md) and the [canonical skeleton contract](../CANONICAL_SKELETON_V1.md).
