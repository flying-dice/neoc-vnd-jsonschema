# neoc-vnd-jsonschema

[![Live CI status](https://github.com/flying-dice/neoc-vnd-jsonschema/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/flying-dice/neoc-vnd-jsonschema/actions/workflows/ci.yml)

<a href="https://github.com/flying-dice/neoc-vnd-jsonschema/actions/workflows/ci.yml">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/flying-dice/neoc-vnd-jsonschema/metrics/dashboard.dark.svg">
    <img alt="Recorded CI snapshot of this module's jobs, feature and unit coverage, and measured performance. Click for details." src="https://raw.githubusercontent.com/flying-dice/neoc-vnd-jsonschema/metrics/dashboard.light.svg" width="420">
  </picture>
</a>

The CI badge above is live. The picture is a recorded snapshot read from this repository's dedicated `metrics` branch: it
is generated from real artifacts hosted by CI runs (the coordinator publishes it after CI), and nothing in it is copied
from another module. Until the shared metrics publisher is released, publication is a manual step and the picture may be
absent or behind `main`; the CI run it links to is the source of truth. Feature coverage measures Rust source lines
executed through the Gherkin `.feature` files, unit coverage measures them independently through the Rust unit tests, and
performance shows measured execution times per Linux architecture. Hosted-runner timings vary.

JSON Schema validation as a native [NeoC](https://github.com/flying-dice/neoc) module: a Rust crate over the
[`jsonschema`](https://crates.io/crates/jsonschema) crate, built as a shared library (`neoc-jsonschema.so`, `.dylib` on
macOS) that `neoc` loads with `require("@jsonschema")`. It is the native rebuild of the old linked-crate
`vnd:jsonschema`.

**Status: unreleased.** No release or tag exists yet, so there is nothing to download; build it from source (see
[Develop](#develop)). `Cargo.toml` says `0.1.0`, which is a placeholder: the first release will tag the next unused
`v<version>`.

## API

```luau
local jsonschema = require("@jsonschema")   -- an alias for the library, see "Get the library"

local schema = assert(jsonschema.compile('{"type":"object","required":["name"],"properties":{"name":{"type":"string"}}}'))

assert(schema:is_valid({ name = "ada" }))   -- the gate: stops at the first violation, builds nothing

local ok, err = schema:validate({ name = 7 })   -- everything that is wrong
assert(ok == nil and err.kind == "invalid")
for _, v in err.violations do
    print(v.instance_path, v.schema_path, v.keyword, v.reason)   -- "/name" "/properties/name/type" "type" ...
end

local _, bad = jsonschema.compile('{"type":"nonsense"}')
assert(bad.kind == "invalid_schema" and bad.path == "/type")
```

| call | result |
|---|---|
| `jsonschema.compile(schema: string \| buffer)` | `(Schema?, CompileError?)`. Compile once and keep it. The draft is the one `$schema` names (2020-12 when none). `CompileError` is `{ kind = "syntax", line, column, reason }` or `{ kind = "invalid_schema", path, reason }`, each with `message` and `op`. |
| `schema:is_valid(value)` | `boolean`. Stops at the first violation. |
| `schema:validate(value)` | `(true)`, or `(nil, ValidationError)` with `kind = "invalid"` and `violations`, a list of `{ instance_path, schema_path, keyword, reason }` in the order the validator found them. |

Declarations are in [`types/jsonschema.d.luau`](types/jsonschema.d.luau), generated from the Rust.

**What a value can be.** Plain data: tables, strings, numbers, booleans, `nil` and the null of a JSON decoder. A value
with no JSON form (a function, a buffer anywhere inside, NaN or infinity, a sparse array, text that is not UTF-8,
nesting past 127 levels, a table that contains itself) makes the call raise; that is a mistake in the call, not a
verdict. References to other documents (`$ref` to a URL or a file) are not fetched, because the crate is built without
its `resolve-*` features.

**`@neoc/json` handles.** A live `@neoc/json` Object or Array handle is accepted too: it is snapshotted through its
`keys`/`get`/`len` methods, so mutations made through the handle are what is validated and JSON nulls stay nulls. A
handle inside a plain table is refused like any userdata (call `:to_table()` first, which drops null properties). Two
limits to know:

- Handles are recognised by `typeof(value)` naming `neoc_json_Object` or `neoc_json_Array`. That detects a public host
  protocol, not identity: any userdata that reports one of those names and has the methods is read the same way.
- Numbers come through the handle's `get` as doubles, so an integer beyond 2^53 is rounded before it is validated.
  Plain Lua numbers are not affected by this path.

## Get the library

There is no release yet, so no archive to fetch. When `v<version>` is tagged, `release.yml` will attach one archive per
machine (`neoc-jsonschema-<version>-<target>.tar.gz`, with its `.sha256`) for Linux x86-64 and arm64 and macOS arm64 and
x86-64; this section will then carry the download steps. Until then, build the library locally with
`cargo build --release` and copy the shared library from `target/release/` to `native/jsonschema.so` (`.dylib` on
macOS), the name the alias below points at.

This module is built against **NeoC v0.3.0**: the library is required through a `.luaurc` alias and granted by its
library name, never by the alias.

```json
{ "aliases": { "jsonschema": "./native/jsonschema" } }
```

```sh
neoc run --allow jsonschema main.luau    # or { "allow": ["jsonschema"] } in neoc.json
```

Native modules aren't supported on Windows. [NeoC's native-modules guide for v0.3.0](https://github.com/flying-dice/neoc/blob/v0.3.0/_docs/native-modules/neoc.md)
has the rest.

**What the grant means.** A native library has the process's full power: a script that holds `jsonschema` can do
anything the process can. This module itself reads values and compiles schemas in memory and does no I/O, but the grant
is not narrower than the library, so give it only to apps that need it and trust where the file came from.

## Migrating from `vnd:jsonschema`

The old module was linked into the NeoC VM and required as `require("vnd:jsonschema")`. Its code is in `_legacy/`, and in
git history: commit `634c4e6` ("Move everything into _legacy") moved it there with no content change, so its parent
`6359b74` is the last commit with the old layout at the root.

- **Callers change.** `require("@jsonschema")` through a `.luaurc` alias instead of `vnd:jsonschema`, and a grant by
  the library name (`--allow jsonschema`).
- **The API shape is kept**: `compile`, then `is_valid` and `validate`, with the same error kinds and violation fields.
  What is new is that `is_valid` and `validate` also read `@neoc/json` handles, and raise on a value with no JSON form.
- **Against a hand-written validator.** With no pinned, checked Luau JSON Schema library to compare to, the bench's
  reference (`bench/bench.lute.luau`, on Lute) is a small interpreter written for one schema: it handles only `type`,
  `required`, `properties`, `additionalProperties`, `items`, `minLength` and `maxLength`. This module does every keyword
  of every draft, with formats and references. The reference does less, so read a ratio with that in mind. It is
  `bench/kit.toml`'s one reference, and is reported NOT MEASURED on linux/arm64, where Lute's published binary is
  unoptimised.
- **Capabilities differ.** The hand-written validator does not tell a list from a record, has no `$schema` drafts, no
  formats and no pointer-addressed violations; this module has all of them, plus compile errors that name the path.
- **Some operations are slower, and that is measured in the open.** The bench gates each operation at 1.5x the
  reference's time and warns over 1.1x, and the numbers are in the snapshot above and in the CI run it links to. Where a
  call is slower than hand-written code that does less, that is what the table says; compile a schema once and reuse it.

## Develop

Every check runs in the neoc module kit, the image of the NeoC version this module builds against, from the repository
root. It builds what it tests and writes reports to `bench/out/`:

```sh
kit() { docker run --rm -v "$PWD:/work" -v neoc-kit-cache:/cache ghcr.io/flying-dice/neoc-module-kit:0.3.0 "$@"; }
kit doctor --strict             # the pins and the DRY rules, as CI checks them; builds nothing
kit spec                        # bench against the Lute reference, then every feature against the built library
kit spec --coverage --no-bench  # feature coverage, through the features alone
kit coverage-units              # unit coverage, through the unit tests alone
kit lint                        # rustfmt's default style and clippy -D warnings
kit units -- --save-baseline=before                      # instructions per call; then -- --baseline=before
```

`NEOC_REGENERATE=1 cargo test --no-default-features --lib` rewrites the declarations after an API change, and
`cargo fmt` formats in the style `lint` checks. CI runs the same checks on Linux amd64 and arm64, and the spec on macOS.
The behaviour is specified in [`features/`](features/) (Gherkin: validation, compile, failures, sizes, untrusted input
and checks); the coverage gates and bench thresholds are in [`bench/kit.toml`](bench/kit.toml) and the workflows.

**Evidence so far.** In one Linux run, 98 Gherkin cases and 15 unit tests passed, and a real host `@neoc/json` handle was
verified to keep its mutations and nulls through validation. That is a record of that run, not a standing claim: counts
change as the suite grows, and the live badge and the CI run are what say whether `main` is green and what the gates
measured.

Two agent skills come with the repository (`git clone --recurse-submodules`, or `git submodule update --init`), linked
for Claude Code from `.claude/skills/`: [neoc-module-dev](.agents/skills/neoc-module-dev/SKILL.md) and
[fd-build](.agents/skills/fd-build/SKILL.md).

## Release (planned)

No release exists. To publish one: set `Cargo.toml`'s `version` to one not yet released, merge, and push the tag
`v<version>`. `release.yml` (NeoC's reusable `native-module-release.yml@v0.3.0`) builds for Linux x86-64 and arm64 and
macOS arm64 and x86-64, checks each library with NeoC v0.3.0, packages
`neoc-jsonschema-<version>-<target>.tar.gz` (the library, `types/jsonschema.d.luau`, `manifest.json`) with its
`.sha256`, and attaches them to the release. Running it by hand from `main` is a packaging rehearsal that builds and
checks the archives and publishes nothing. When the first release exists, this README will gain the download steps.

## NeoC version

Pinned to NeoC v0.3.0 in `Cargo.toml` (`neoc-module`, `neoc-module-spec`, locked in `Cargo.lock`), `ci.yml`,
`release.yml` and the kit image (`:0.3.0`). To move, change all of them together and run
`cargo update -p neoc-module -p neoc-module-spec`, then regenerate the declarations and run every check.

## Licence

MIT or Apache-2.0, at your option, as NeoC: [LICENSE-MIT](LICENSE-MIT), [LICENSE-APACHE](LICENSE-APACHE).
