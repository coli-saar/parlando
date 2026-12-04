# Agent Instructions

## Parlando branding

Whenever a logo includes the name “Parlando”, use the [official Parlando wordmark](brand/parlando-wordmark.svg). The asset supplies both the symbol and its lettering. Use the standalone mark only for icon-only placements.

## Releases
- Follow [`docs/development/releasing.md`](docs/development/releasing.md) for every Parlando release.
- Treat the Rust `parlando` crate and `@coli-saar/parlando-client` as one lockstep release. Unless the user requests another version, increment the current version by `0.0.1`.
- Do not publish either package unless the user explicitly requests actual publication.

## Git commands require explicit authorization
- Do not execute any `git` command unless the user specifically asks for that command or Git operation.
- General requests to inspect, edit, test, or clean up the repository do not authorize Git commands.
- Do not infer authorization from phrases such as "under version control," "tracked," "untracked," or "ready to commit." Explain any required Git operation and wait for an explicit request.

## Document technical choices
- Document technical choices in `notes/technical-decisions.md`.
- When making implementation decisions, record the context, chosen approach, tradeoffs, and any follow-up questions or risks.
- Keep technical-choice notes focused and durable enough for future contributors to understand why the decision was made.

## Separate public documentation from internal notes
- Keep `docs/` entirely user-facing and under version control. Write it as task-oriented technical documentation that follows the academic-exposition style: establish the reader's mental model, state current behavior and limitations, and avoid proposal or work-log language.
- Keep implementation plans, design explorations, audit working papers, private drafts, and technical-decision history in `notes/`. The directory is ignored and must not be committed or linked from versioned public documentation.
- A research paper or worked experiment belongs in `docs/` when it is intended to teach users or demonstrate a supported Parlando workflow. Private experiment logs and working drafts remain in `notes/`.
- When internal work becomes a supported user-facing contract, write a fresh document in `docs/` rather than publishing the internal note verbatim. Move stale design specifications out of `docs/` when they no longer describe a supported public task.

## Code quality
- Document each functional unit in its source. Explain the behavior or state it owns, what it receives from neighboring units, and what those units may rely on. Keep existing contracts with the code that enforces them when moving or splitting a unit.
- Leave comments in your source code that document each function.
- For public traits/structs/functions, include detailed user-facing comments suitable for public rustdoc documentation.
- Avoid keeping legacy code around. Our aim is a clean codebase, not the preservation of old code parts. If it can be cut without compromising functionality, cut it.
- Existence of a test for a piece of code does not justify keeping that code around. Consider deleting both the test and the piece of code.
- Aim for clean generalizations over ad-hoc patches.

## Database schema changes
- Parlando migrates old database schemas automatically on startup. Every schema change must ship as a migration step; never ask operators to convert a database by hand.
- Migrations live in `rust-server/src/storage/migration.rs` as an ordered, contiguous chain with one step per schema version. To change the schema, update the table definitions in `rust-server/src/storage/schema.rs` to the new design and append exactly one step whose target is the next version. Do not edit a step that has shipped.
- Startup migrates every database the server will open: the standalone server's database and, on a deployment host, each game's research database under `<store>/games/<id>/game.sqlite`. Before migrating, the runner writes a consistent backup beside the database; each step then runs in its own transaction that also records its version, and the result is checked for integrity and foreign-key violations.
- While migrations run, the server already listens: `/` shows a progress bar that stays until migrations are complete, `/health` succeeds so platform health checks pass, and every other route, including login, answers `503`. A game whose database cannot be migrated stays offline on the host; the other games start normally.
- A migration step must preserve all information that has a clean correspondence in the new model. When old data is less expressive, derive the new value from durable records such as events where possible, and document any unavoidable loss or interpretation in the step's comment.
- Remove superseded columns and representations in the step itself. The finished database exposes only the new design; the backup is the recovery mechanism, not a second supported format. Do not add compatibility readers, fallback paths, or legacy schema branches outside the migration chain.
- Every migration step needs a test that writes a database at the previous version, migrates it, and checks the converted values, the schema version, and that the store opens it.
- Record each new schema version, its correspondence, and any historical-data limitations in `notes/technical-decisions.md`.

<!-- graft:start -->
## Graft — repo context graph

This repo is indexed in `graft/`: small linked markdown nodes that explain each
system and carry exact file:line spans, kept in sync with the code through git.

For ANY task here — understanding how something works, finding where code lives,
or scoping a change — get context from the graph before grepping or opening
source files. Re-ask freely (it's cheap) and reuse literal identifiers you
already have (symbol, error string, file name) as the query. New to this repo?
Run `graft map` first — a token-budgeted orientation (dir clusters, hubs,
hotspots), no LLM, no key.

- Run `graft ask "<your question>" --source` → ranked nodes with the relevant
  code spans inlined (each hit's ≤8-line crux by default; `--full` for whole
  definitions when the crux isn't enough). Match the tool to the task shape:
  for understanding or editing, the top node IS the answer — cite its
  `covers:` file:line spans and edit straight from `--source`. For
  exhaustive tasks ("every occurrence / every caller of this pattern"), ranked
  results are top-N, not complete — run `graft grep "<literal>"` instead
  (exhaustive over indexed files, grouped by enclosing symbol), falling back
  to raw `grep -rn` only for unindexed files.
- `graft skeleton <file>` → every definition's signature + span, ~10× cheaper
  than reading the file; use it to skim an API surface.
- `graft callers <symbol>` gives precomputed, exact edges — who calls this.
  Add `--direction out` for what it calls, or `--depth N` to walk
  transitively for the full blast radius. For structural questions, skip
  ranking and use this directly.
- Or browse: `graft/INDEX.md` lists every node; follow the links.
- Monorepos and folders of multiple repos rank fairly across sub-projects —
  hits carry `[scope/]` labels naming which one they're from. Narrow with
  `graft ask "<task>" --in <scope>/` once you know where you're working.

If a returned span is truncated ("+N more lines"), open the file at that exact
range before finalizing. Only open source files when a node genuinely lacks a
needed detail, and then at the exact file:line the node points to — never
re-read whole files.

After big code changes, refresh the graph with `graft build` (deterministic,
no API key, $0).
<!-- graft:end -->
