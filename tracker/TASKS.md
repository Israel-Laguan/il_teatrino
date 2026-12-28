# Open work

This list says which work is open, planned or parked. The plans that it links to have the details. A task leaves it when it is done or closed.

**Finished tasks are in git**, with their results and the board that they were on: `git show 19db29e:tracker/TASKS.md` and `git show 19db29e:tracker/BOARD.md`. What was decided since is [below](#closed).

## Waiting for a Jackdaw release

[PR-015](prs/PR-015.md) starts with the first stable Jackdaw after 0.20.2. On 2026-12-27 there was none.

- [ ] **T-104** Port to the new Jackdaw, Bevy and Rust versions, and update the pins and compatibility docs
- [ ] **T-105** Check that old scenes open, save and capture the same after the port

## Planned

[PR-017](prs/PR-017.md) is the plan for the generated mannequin: eyes, mouth, hair, face fit and joints (T-110 to T-114).

## Parked

Nobody works on these. Each waits for one thing.

| Task | What it is | What it waits for |
| --- | --- | --- |
| **T-005** | The same cold capture in every editor session. One or two pixels can differ | The Matrix models from Sketchfab, in `input/sketchfab` of a Ragatta checkout, because only the RED-LOOK and CROSSWALK cuts show it. [What was tried](../docs/VERIFICATION.md#determinism) |
| **T-014** | A person reviews the Matrix and CelOutline sheets | The same models, to make the sheets, and then the maintainer's review. [How to make them](../docs/VERIFICATION.md#matrix-and-celoutline) |
| **T-124** | Test the face names on a model that was made with only FACS or SRanipal shapes | Such a model with a licence that allows it. None was found on 2026-12-24 and 2026-12-27 |
| **B-001** | Cleric and Monk rigs of `input/quaternius-ubc`: the feet hang on the root and not on the shins, 178.35° off | A new export with the feet below the shins, or a decision to support such rigs |
| **B-002** | `input/quaternius-ubc/Mannequin.glb` is a saved 404 page of 14 bytes | The real file |

<a id="closed"></a>
## Closed on 2026-12-27 and 28

This list stays until the next clean-up. "Decided" means that the maintainer did.

| Task | Result |
| --- | --- |
| **T-062** Corners of the lips in `smirking` | Decided: a [known limit](../docs/SILENT_ACTING.md#limitations). They cross by up to 2.1 mm, and every correction showed the teeth |
| **T-083** Hosted release check | Decided: a [step of the release process](../docs/RELEASE_PROCESS.md#fresh-runner-installation-evidence) instead of a task |
| **T-084** Live walkthrough | Decided: a duplicate. The walkthrough passes, and what is open there is T-005 |
| **T-116** Review of `optimize --simplify` | Done on 2026-12-28: the maintainer looked at the pictures with textures and motion, and accepted it for models seen from far away. [What they show](../docs/MODEL_TOOLS.md#optimize) |
| **T-117** Files from Mixamo and a VRM program | Done, see [real files](../docs/MODEL_TOOLS.md#files-from-other-programs) |
| **T-118** Start of a one-shot clip with a seed | Decided: it stays, because saved scenes depend on it. [Documented](../docs/CUTS.md#what-a-cut-can-set), and a test holds it |
| **T-120** `test_rocketbox_pack` with an old pack | Done: it passes with a new pack, and says that an old one is too old |
| **T-121** A bar with the palms up | Decided: not built. A [known limit](../docs/SILENT_ACTING.md#limitations) |
| **T-127** Search in all scenes | Done, see [labels and search](../docs/CUTS.md#in-all-scenes) |
| **T-128** Cost of faces and hands, shared profiles, skipped updates | Done, see [crowds that play](../docs/VERIFICATION.md#crowds-that-play). Profiles are not shared, because it would save nothing |
| **T-129** Contact sheet of a renamed scene | Done, see [contact sheet](../docs/CUTS.md#contact-sheet) |
