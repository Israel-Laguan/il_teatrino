# Expose portable model tools to browsers

IT-WEB • IT-WEB-001 through IT-WEB-012 • Step 6 • Requires import optimize.

Il Teatrino `6309cab4e6bf47d47ec596f73392b9c1f7658693` → scene-cli `1668a5e1d1a165e1baa7cbc9a555ffe9bfcd602b`. Preserve this behavior before retirement. The source implementation has no direct path match. Audit overlaps before adding APIs.

## Existing implementation

The worker runs the Rust model tools through wasm-bindgen. The preview uses Three.js. Preserve the worker boundary and byte ownership. Carry the tools lockfile and browser package lock from the pinned source. Use wasm-bindgen 0.2.131 and a compiler with a wasm32 backend for meshopt.

- [browser/bench/job.ts](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/browser/bench/job.ts) — Engine, Step, Files, Job, Result, serve, repeat, ms, start
- [browser/bench/page.ts](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/browser/bench/page.ts) — query, engine, names, load, files, job, result, worker
- [browser/bench/run.ts](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/browser/bench/run.ts) — RUNS, pages, models, types, sha, json, server, path, body, file, field, peak
- [browser/bench/typescript.ts](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/browser/bench/typescript.ts) — parse, view, end, json, io, document, packed, large
- [browser/bench/wasm.ts](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/browser/bench/wasm.ts) — module wiring or data
- [browser/src/job.ts](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/browser/src/job.ts) — Files, Job, Opened, Converted, Reply, run, worker
- [browser/src/main.ts](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/browser/src/main.ts) — element, found, text, views, isModel, megabytes, attempt, mine, buttons, done, forgetResult, forgetModel
- [browser/src/preview.ts](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/browser/src/preview.ts) — dispose, Preview, sun, wanted, manager, blobs, missing, isText, loader, box
- [browser/src/worker.ts](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/browser/src/worker.ts) — text, open, files, file, bytes, converted, source
- [browser/wasm/src/allocator.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/browser/wasm/src/allocator.rs) — HEADER, layout
- [browser/wasm/src/lib.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/browser/wasm/src/lib.rs) — Source, Output, new, add, needs, inspect, joints, canonicalize, optimize, output, read, report

- [browser/vite.config.ts](../../../browser/vite.config.ts) — defineConfig

## Implementation and acceptance

1. Review [#9](https://github.com/Israel-Laguan/scene-cli/issues/9). Extend overlapping work there. Reproduce the source with `cd browser && npm ci && npm run wasm && npm test` in its own checkout.
2. Use [patches/web.diff](../patches/web.diff) (REFERENCE_DIFF). Read the new-file diff as source evidence only. Extract the named behavior into destination APIs and translate imports, paths and error handling. Target `browser (new)`. Review [dependencies](../dependency-map.md) and the [full symbol index](../feature-inventory.json).
3. Add destination tests before wiring consumers. Build WASM then run worker tests. Compare browser and native inspection on the same bytes. Verify failures free buffers and leave the next job usable.
4. Run the affected destination suites and compare results to the pinned source. Reject silent changes to existing scene JSON or CLI behavior.

Inputs and risks include browser test buffers. Related tests include browser/test. Use [fixtures](../regression-matrix.md) and report any missing inputs. Keep attribution and avoid distributing external models. No editor dependency in the portable core, repository replacement or speculative anatomy modules.

## Regression evidence

Start with [browser/test/wasm.test.ts](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/browser/test/wasm.test.ts) (`test(`). Use [the solvers fixture](../fixtures/solvers.json) for context. Fetch the preservation branch or its bundle for the migration files. The source baseline predates those files.
