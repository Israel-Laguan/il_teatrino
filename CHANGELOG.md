# Changelog

All notable changes to Il Teatrino are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [v1.1.1] - 2026-12-29

This version repairs photos and the export of frames, and makes the export faster. Nothing else changes. Scenes from 1.1.0 open as they are, and it needs Jackdaw 0.20.2 too.

### Fixed

- **Photos and exports could stop with "scene or material inputs changed" although nothing had changed.** On a computer with a graphics card, 1.1.0 stopped every export of a scene with one person after a few pictures, and 6 of 20 photos of it. The scene is compared at the end of each update now, as it is drawn. [What was measured](docs/VERIFICATION.md#photos-that-stopped).

### Changed

- **Exports of frames are about 2 to 3 times faster**, and give the same pictures. In the measured scenes it was about 2 times on a graphics card, and about 3 times on software Vulkan. The next frame is set up while the last one is on its way, and the view of the editor draws the scene once for each frame instead of all the time. [What was measured](docs/VERIFICATION.md#speed-of-an-export).
- An export reads the files of the scene once more at its end, instead of after each frame. If one has changed, the folder stays `.partial`, but the frames up to then can be in it.

## [v1.1.0] - 2026-12-29

This version is about silent acting and about cuts: faces, eyes, hands and held props that play on a timeline, settings and takes for each cut, and frames for a video. The mannequins are new too.

**Before you upgrade, keep a copy of your project.** Older scenes open in 1.1.0. Once saved, version 1.0.0 cannot read their new settings. Most scenes look the same, but hands on held props move, and some faces can change. The [upgrade guide](docs/compatibility/UPGRADE_PATH.md#from-100-to-110) has the steps and says what can look different. This version needs Jackdaw 0.20.2, like 1.0.0.

### Changed

- **Mannequins look different.** The highpoly and midground packages have new eyes, mouths, noses, brows, beards and hair that lie on the skin and follow the [face shape](docs/CANONICAL_SKELETON_V1.md). Arms, legs, neck and torso flow into each other instead of being separate pieces, and palms are no longer upright. Their clothes are made the same way: shorts reach the knee, and tops hang over what is worn below. The lowpoly mannequin stays simple, and only the gaps of its face got smaller. Scenes open with the same settings. Run the generator again for the new files. Files that you generated before still work and look as they did.
- A model without finger joints can say [how deep its palm is](docs/CANONICAL_SKELETON_V1.md#21-base-skeleton-kind-canonical_humanoid). The new mannequins do, so props lie on their thinner palms, and their arms stand a little differently in a grip.
- **The Il Teatrino, Acting and Compare windows are built from cards** that open and close. The Il Teatrino panel follows the [order of the work](docs/CUTS.md#in-the-panel): cuts, playhead, takes and photo, notes and labels, export, picture look, and tools for the selected actor. No button or command is gone.
- The report of a model is one line in the panel, and opens with a click. Its problems are always visible.
- The reason of a refused button stands at the bottom of each window, also for buttons that only wrote it to the log before.
- An actor with a seed starts a clip with `once` partway, as before. That is [documented](docs/CUTS.md#what-a-cut-can-set) now.
- Maintain the cut evaluation crate in this repository instead of fetching it from Ragatta.
- Capture publishes a complete batch or nothing. It refuses missing asset digests, cancels when the sample changes, and writes the sample record last.
- Share material variants between actors, skip unchanged poses, and suspend actors that no camera or shadow has needed for 30 frames.
- **Held props look different.** Hands with at least two mapped fingers besides the thumb are measured, so palm and fingers meet the prop, and the forearm takes half of the twist. Hands with all five digits grip a thin bar palm first, unless it has a `driver` and a `rotation`, and close on the skin around other props. A prop with a `driver` but no `rotation` also moves in its hand. Saved scenes load unchanged, but hands on held props move. See [Hands](docs/VERIFICATION.md#hands).
- `il_teatrino.hand.finger` limits each angle to what a finger can do. Saved offsets keep their values, and `il_teatrino.pose.set_bone` has no limits.
- Hand targets just out of reach pull the upper arm along, by at most 15% of its length.
- Elbows of gripping arms point backwards beside the hip and forwards above the head. They no longer swing around when a hand reaches down beside the body.
- New scores start at version 3 of the performance JSON, with `faceLimits`. Version 1.0.0 refuses them. Existing scores play as before, except on models whose [face names](docs/CANONICAL_SKELETON_V1.md#optional-rig-bindings) are recognized now. Adding a new gesture to one raises it to version 3, without `faceLimits`. A hand that has gesture tracks keeps using them, at the same version.
- `il_teatrino.hand.gesture` keys the new [gestures](docs/SILENT_ACTING.md#gestures).
- Face shapes with a [known name](docs/CANONICAL_SKELETON_V1.md#optional-rig-bindings) from ARKit, FACS, SRanipal, Oculus or Headbox play without an alias in the model. A score that named such a channel had no effect on these models before.
- A refused command for an actor tells its MCP caller the reason, not only the log. `il_teatrino.performance.load` names the field that is wrong. Finger and wrist angles that are limited are reported too.
- Creating a cut and changing a model are one undo step each, instead of two.
- `il_teatrino.cut.create_from_camera` refuses a name that another cut has.
- `il_teatrino.face.set` saves a name without a side as both sides, if the face only has those. Such names had no effect before. Saved scenes stay as they are.
- **A command for an actor changes only the active cut.** Before, it changed the actor in every cut. Use `cut=scene` for that, or name another cut. If the active cut does not show the actor, the command is refused.
- **Older scenes move to [settings per cut](docs/CUTS.md) when they open**, as one undo step, and look the same. The scene then counts as changed. Version 1.0.0 cannot read the new settings, so keep a copy for it.
- Commands for cuts, capture, core scenes, mannequins, models, materials, lights and post-processing say why they are refused. `cut.apply` and `cut.record_key` refuse a wrong `which` instead of using the start.
- `il_teatrino.cut.readiness` reports to its caller, not only to the log.
- A photo works if the camera follows an actor that moves in the cut. Before, it was always cancelled.
- **A photo from `il_teatrino.cut.capture` never replaces a file**, and keeps the settings as a [take](docs/CUTS.md#takes). Scripts that write to the same path again need `preview`, which replaces only another preview.
- Report frame-time percentiles, load time, GPU memory, draw calls and resource counts in the crowd benchmark.

### Added

- **Search [all saved scenes](docs/CUTS.md#in-all-scenes) of the project** for a cut by name, beat, note or label, in the panel and with `all_scenes` of `il_teatrino.cut.list`. A click opens the scene at that cut.
- A field in the panel gives a cut another name.
- `il_teatrino.performance.sample` reports the time for faces and for hands, and how often each actor was held still while a cut played.
- [Start a scene](docs/SILENT_ACTING.md#start-a-scene) without typing names or JSON: the Acting window lists the avatars, clips and props of the project, and adds actors and props. For MCP, `il_teatrino.character.add`, `il_teatrino.cut.add_actor` and `il_teatrino.grip.add`.
- [Settings per cut](docs/CUTS.md): one actor can have another place, clip, pose, outfit, face, performance, contacts and prop in each cut, and lights and materials can have their own values.
- `il_teatrino.cut.get` and `il_teatrino.cut.change`: read a cut with a fingerprint, and change several things as one undo step.
- [Takes](docs/CUTS.md#takes): a photo keeps everything the cut shows. Load, choose, hide or start again from one.
- [Frames for a video](docs/CUTS.md#frames-for-a-video): `il_teatrino.cut.export`, `il_teatrino.cut.export_stop` and buttons in the panel write a cut as numbered pictures. `tools.rendering.encode` makes an MP4 of them.
- [The order of the cuts](docs/CUTS.md#the-order-of-the-cuts): `il_teatrino.cut.list`, `il_teatrino.cut.move` and `il_teatrino.animation.play_all`, and buttons in the panel. `il_teatrino.cut.export_otio` writes the order with the exported frames for a video editor, as OpenTimelineIO.
- [Compare two takes](docs/CUTS.md#compare-two-takes) side by side in the new **Compare** window or with `il_teatrino.take.compare`. The panel marks [takes from an older scene](docs/CUTS.md#takes-from-an-older-scene), and `il_teatrino.take.check` also finds changed models, pictures and clips. The `.sample.json` of a photo now has the model file of each node.
- [Settings for other cuts](docs/CUTS.md#settings-for-other-cuts): `il_teatrino.cut.spread` lists every old and new value first, and changes all cuts as one undo step.
- [Labels and search](docs/CUTS.md#labels-and-search) for cuts, and [notes with ticks](docs/CUTS.md#notes-with-ticks) that can name a frame: `il_teatrino.cut.label`, `il_teatrino.cut.note`, more parameters for `il_teatrino.cut.list`, and fields in the panel.
- A [contact sheet](docs/CUTS.md#contact-sheet) of all cuts: `il_teatrino.cut.contact_sheet`.
- [Clean up files](docs/CUTS.md#clean-up-files) that nothing uses: `il_teatrino.files.list`, `il_teatrino.files.clean` and `il_teatrino.files.empty_trash`. They move to a trash folder first, and only after a list.
- `il_teatrino.cut.clone`, `il_teatrino.cut.erase` and `il_teatrino.character.duplicate`, each as one undo step.
- Takes, single frames, clone, erase and a note for the cut in the panel.
- Cuts can play clips from Jackdaw's timeline on their playhead.
- `il_teatrino.performance.memory`: what the meshes and textures of each actor take, and how much of it is shared.
- [Eyes and gaze](docs/SILENT_ACTING.md#eyes-and-gaze): `look` aims each eye at the camera, an actor's eyes, a held prop, an object or a point, and the head follows. `eyes` sets how far they turn and converge. The gaze of scores without these fields plays as in 1.0.0. See the [measurements](docs/VERIFICATION.md#eyes).
- `il_teatrino.gaze.look` and `il_teatrino.gaze.limits`, and tracks for single eyes.
- `il_teatrino.hand.inspect`, `grip.inspect` and `contact.inspect`, which describe an actor at the current frame. See [Look before you change](docs/MCP_TOOLS.md#example-look-before-you-change).
- `il_teatrino.face.blend`, which keys a mix of expressions and lets the others fade out.
- A `region` for `il_teatrino.performance.reset`: the face, the eyes, one hand or the grip.
- `limits` for `il_teatrino.face.set`, the face limits without a performance.
- Ten [example scenes](docs/SILENT_ACTING.md#example-scenes) of silent acting, and a tool that makes comparison sheets of them.
- An **Acting** window with the face, eyes, hands and grips of the selected actor. See [Silent acting](docs/SILENT_ACTING.md).
- [Grips](docs/SILENT_ACTING.md#grips) with contact shapes (boxes, cylinders, capsules, spheres and several of them together), a separate `closeL` and `closeR` strength, and timed holds in version 3 of the performance JSON.
- `il_teatrino.grip.pick_up`, `grip.hold`, `grip.reposition`, `grip.release` and `grip.handoff`. See [Pick up a prop](docs/MCP_TOOLS.md#example-pick-up-a-prop).
- `lift` for `il_teatrino.grip.hold` and `grip.handoff`, and `meet` for a hold: an arm that hangs down [lifts its prop](docs/SILENT_ACTING.md#lift-a-prop-for-the-other-hand) for the other hand.
- A report when two hands on a prop overlap, also from opposite sides.
- 13 hand [gestures](docs/SILENT_ACTING.md#gestures) with intensity, blending, corrections for single fingers, mirroring and timing. Those in which the hand touches something are fitted to the skin. New are `present`, `cylinder`, `precision`, `phone` and `write`.
- [Face limits](docs/SILENT_ACTING.md#face-limits), which reduce how far lips, lids and tongue go through each other, and make expressions more symmetric. See the [measurements](docs/VERIFICATION.md#faces).
- The morph behind each facial channel, one-sided shapes and incomplete expressions in `inspect`, `il_teatrino.model.inspect` and `il_teatrino.face.inspect`.
- `inspect`, `canonicalize` and `optimize` commands for GLB and glTF models. Conversion supports humanoid rigs with canonical, VRM, 3ds Max Biped or Mixamo joints, the RPG characters of Quaternius, whose feet hang on the root, and his Universal Animation Library. See [Model tools](docs/MODEL_TOOLS.md).
- The selected model's capabilities, problems and fixes in the panel, and through `il_teatrino.model.inspect`, `model.capabilities` and `model.validate`.
- Live editor checks for the scene lifecycle, the tutorials, the 12 Matrix cuts and crowds. See [Verification](docs/VERIFICATION.md).
- The model tools as a local web page, with a preview and a selector for each joint. See [In a browser](docs/MODEL_TOOLS.md#in-a-browser).
- `il_teatrino.hand.wrist`, and an `oppose` angle that swings the thumb in front of the palm. See [Finger and wrist angles](docs/MCP_TOOLS.md#example-key-an-actors-performance).
- Elbow targets in `il_teatrino.contact.set`, with the same time windows as hands and feet.
- The measured palm and fingers of both hands in `il_teatrino.model.inspect`.
- A `seed` for `il_teatrino.animation.set`, so that actors with the same clip do not move together.
- Crowd checks at mixed detail, memory checks over repeated loads, and measurements of motion and heads across the Rocketbox catalog.
- Rocketbox anatomy checks before fitting, contact target diagnostics, and a report of facial channels a model lacks.

### Fixed

- **Mannequins that come into view with a cut show their own face.** Their eyes, mouth, brows and hair stood still, or showed the expression of another mannequin, until something about them changed. Scenes with several mannequins can look different for that reason: they show the expressions that were set.
- The editor no longer crashes if the quality or the model of a mannequin changes while its hair, face or prop is still loading.
- **Captures no longer depend on which model loads first.** Two editor sessions could draw the same frame with different pixels. Where two surfaces have the same depth in a pixel, the last one drawn wins, and solid meshes are drawn in the order of the scene now. Transparent ones are not sorted. Such pixels can differ once from captures of earlier versions. [What was measured](docs/VERIFICATION.md#determinism).
- **Crowds with automatic detail run faster.** An actor near the size where its detail changes made the editor replace all actors of the same file, every few frames.
- The contact sheet stays in the Compare window when its scene gets another name after another tab was open.
- The records of photos and exports list their actors in the same order in every session. The order could change between two starts.
- The Il Teatrino panel scrolls. Before, takes and the note were out of reach in a window of usual height once an actor was selected.
- Edits to the cuts of a loaded core scene can be undone and are saved. The first edit copies the camera of the cut into the document.
- Treat the native right blink of Rocketbox heads as a blink, so that it is not added to other blinks. [Upgrade existing GLBs](docs/ROCKETBOX.md#upgrade-existing-glbs) to get this.
- Preserve textured clothing during cut staging and rebinding.
- Validate scene assemblies and rig targets, and preserve checked undo and redo behavior.
- Correct cut interpolation, camera validation, morph overrides, and particle limits.
- Save cuts, recorded keyframes, lenses, light keys and pose variations made in the panel or through MCP. They were lost when the scene closed.
- Save and undo skin sheen, base mesh, quality and LOD changes. The scene file kept the previous model.
- Record keyframes and lenses on cuts of a loaded core scene.
- Keep animating an actor whose prop or garment is still in view.
- Keep character controls after an undo.
- Undo the first edit after opening a scene. It stayed on performances, faces, contacts, animation layers and recorded cut keys if the scene file left the field out.
- Keep the rest pose of the fingers when a prop appears. Fingers bent twice as far as asked.
- Remove the undo step that did nothing after each panel edit.
- Apply poses authored while another cut was active.
- Draw skinned characters in every depth and semantic-ID capture, and leave selection boxes out of captures.

## [v1.0.0] - 2026-12-21

### Added

#### CI/CD Pipeline (F-027)
- Added GitHub Actions workflows:
  - `release.yml`: Main release workflow with preflight, platform builds, and publishing
  - `build-linux.yml`: Linux-specific build configuration
  - `build-macos.yml`: macOS-specific build configuration
  - `build-windows.yml`: Windows-specific build configuration
- Added build scripts:
  - `scripts/build-linux.sh`: Linux build automation
  - `scripts/build-macos.sh`: macOS build automation
  - `scripts/build-windows.ps1`: Windows build automation
- Added packaging and verification:
  - `scripts/package.sh`: Sign and package extension bundles
  - `scripts/verify-bundle.sh`: Verify bundle integrity
- Added composite action:
  - `.github/actions/build-extension/action.yml`: Reusable build logic
- Added Rust release automation:
  - `tools/release/main.rs`: Release validation, SDK management, and metadata generation

#### Installation Documentation (F-028)
- Created comprehensive installation guides:
  - `docs/INSTALLATION.md`: Main installation guide with both paths
  - `docs/QUICK_START.md`: Quick start tutorial
- Created platform-specific guides:
  - `docs/install/INSTALL_LINUX.md`: Linux installation
  - `docs/install/INSTALL_LINUX_PREREQ.md`: Linux prerequisites
  - `docs/install/INSTALL_LINUX_VERIFY.md`: Linux verification
  - `docs/install/INSTALL_WINDOWS.md`: Windows installation
  - `docs/install/INSTALL_WINDOWS_PREREQ.md`: Windows prerequisites
  - `docs/install/INSTALL_WINDOWS_VERIFY.md`: Windows verification
  - `docs/install/INSTALL_MACOS.md`: macOS installation
  - `docs/install/INSTALL_MACOS_PREREQ.md`: macOS prerequisites
  - `docs/install/INSTALL_MACOS_VERIFY.md`: macOS verification

#### Release Automation (F-029)
- Added `CONTRIBUTING.md`: Contribution guidelines
- Added `docs/RELEASE_PROCESS.md`: Release process documentation
- Added tag-based GitHub Release publishing with release notes extracted from this versioned changelog section.

### Changed

- Updated `Cargo.toml`:
  - Added `repository` field
  - Pinned `jackdaw_extension` to `=0.20.2`
  - Added `[profile.release]` with `strip = "debuginfo"`
- Updated `jackdaw.toml`:
  - Pinned Jackdaw version to `0.20.2`
  - Added SDK version comments
- Updated `.gitignore`:
  - Added `/dist/` and `*.pk8`
- Updated `README.md`:
  - Reorganized installation section
  - Added platform compatibility table
  - Added pre-built and source build instructions
  - Updated development and testing sections

### Fixed

- Fixed extension packaging for different platforms
- Improved error handling in build scripts
- Resolved SDK version mismatch issues

### Deprecated

- Manual build process (replaced by automated CI/CD)

### Removed

- N/A

### Security

- Added publisher key signing for all extension bundles
- Added SHA-256 checksum verification for all releases
- Improved security documentation in installation guides

### Extension Features

- Create cuts from the current camera, record endpoints, and preview the start, middle, and end views.
- Detect compatible canonical humanoids and provide pose, appearance, facial, gaze, hand, and performance controls.
- Capture a frame from the active cut and write separate provenance data; direct extension operators through Jackdaw's MCP interface.

### Compatibility

- Project pins: Jackdaw 0.20.2 and Bevy 0.20.
- Configured release targets: Linux x64 GNU, Windows x64 MSVC, and Apple Silicon macOS. Each published asset must pass the release workflow's verification and install checks.
- Intel macOS is not configured because Jackdaw 0.20.2 does not publish an Intel SDK.

### Known Limitations

- Character controls require compatible rig metadata, and motion capture features remain experimental.

## [v0.5.0] - 2024-XX-XX

*(Previous releases not documented in this changelog)*

---

## Release Metadata

For detailed metadata about each release, see the `release-metadata.json` file included with each release.

## Verification

To verify the integrity of your download:

```bash
# For Linux
sha256sum -c checksums-linux.txt

# For Windows (PowerShell)
$expected = (Get-Content checksums-windows.txt -Raw).Trim().Split()[0]
$actual = (Get-FileHash -Algorithm SHA256 il-teatrino-1.0.0-x86_64-pc-windows-msvc.jdext).Hash
if ($actual -ne $expected) { throw "Checksum mismatch" }

# For macOS
shasum -a 256 -c checksums-macos.txt
```

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md) for information on how to contribute to Il Teatrino.
