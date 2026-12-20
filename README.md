# Il Teatrino

A [jackdaw](https://github.com/jbuehler23/jackdaw) editor extension.

- Open this folder in jackdaw and use Rebuild Project to load or update it.
- The extension surface (operators, panels, menus, keybindings) lives
  behind `jackdaw_extension`; see the `examples/extension/` directory in the
  jackdaw repository for working samples of each.
- An extension that returns a Bevy plugin from `app_plugin` gets it added
  when the editor starts, so installing or enabling it needs a restart.
- `cargo check` works standalone for IDE support; the editor performs
  the real builds into `.jackdaw/` (gitignored).

## Matrix spike · v0.3.1

See the [audit](../matrix-lab/AUDIT.md), [run instructions](../matrix-lab/README.md) and [side-by-side comparison](../../../renders/compare/il-teatrino/reference.png). The isolated Jackdaw install loads the signed bundle on startup. The v0.2.0 source snapshot remains in [matrix-lab](../matrix-lab/lib-0.2.0.rs).

Open `scenes/matrix_complete.bsn` in demo-project. Use `il_teatrino.cut.apply` with a cut name and a zero-based frame. A 48-frame shot ends on 47. The stage initializes on the first apply. Named pose edits use `entity` for the unique character root and `bone` for its raw glTF joint. Selecting one pose root works as well. The original raw-name presets cancel on incompatible rigs. Use the batch driver for verified captures because `il_teatrino.cut.capture` queues an asynchronous readback.

## Cinematic Rocketbox pipeline · 0.5.0

Start with [the conversion, editing and verification guide](docs/ROCKETBOX_PIPELINE.md). Open `scenes/rocketbox/lab/portrait.bsn` and apply the cut named `portrait`. The [live editor evidence](../demo-project/renders/rocketbox/evidence/) includes comparison sheets and videos. The original Rocketbox and CMU preview scenes remain available.

## Silent acting · 0.6.0

See [authoring, scenes and verification](docs/SILENT_ACTING.md).
