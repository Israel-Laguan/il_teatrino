# Open work

This list says which work is open. The plans that it links to have the details. A task leaves it when it is done or closed.

**Finished tasks are in git**, with their results and the board that they were on: `git show 19db29e:tracker/TASKS.md` and `git show 19db29e:tracker/BOARD.md`. Those closed on 2026-12-27 and 28 are in `git show 3fd6fe3:tracker/TASKS.md`. Two were closed after that: the same capture in every session ([T-005](../docs/VERIFICATION.md#determinism), solved) and the review of the Matrix and CelOutline sheets ([T-014](../docs/VERIFICATION.md#matrix-and-celoutline), accepted by the maintainer). The mannequin plan, T-110 to T-114, is in `git show 7444d85:tracker/prs/PR-017.md`. The maintainer accepted the pictures of each of its tasks.

The project is mostly complete and in [maintenance](../CONTRIBUTING.md#project-status).

## Open to contributors

Nobody works on these. Say so in an issue if you start one.

- [ ] **Slow exports:** an export of 25 people sometimes takes about 260 ms for each picture instead of 100 ms. [What was measured](../docs/VERIFICATION.md#on-a-graphics-card-and-against-other-renderers). The cause is unknown
- [ ] **Other computers:** install a published bundle on Windows, macOS or another Linux, and report what works, for the [compatibility matrix](../docs/COMPATIBILITY_MATRIX.md)
- [ ] **Live checks on other systems:** most of [Verification](../docs/VERIFICATION.md) ran only on Linux
- [ ] **The browser page** for the [model tools](../docs/MODEL_TOOLS.md) works, but is not hosted anywhere

## Waiting for a Jackdaw release

[PR-015](prs/PR-015.md) starts with the first stable Jackdaw after 0.20.2. On 2026-12-28 there was none.

- [ ] **T-104** Port to the new Jackdaw, Bevy and Rust versions, and update the pins and compatibility docs
- [ ] **T-105** Check that old scenes open, save and capture the same after the port
