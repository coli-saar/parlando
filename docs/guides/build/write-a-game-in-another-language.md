# Write a game in another language

The host does not run Python or Rust code as such. It runs a WebAssembly component that implements a small, versioned interface. Any language that can produce such a component can therefore be used to write the rules of a Parlando game. The Python and Rust SDKs are conveniences that implement the interface for you. This guide describes what a component in another language must provide.

## The interface

The component exports the `game` world of the WIT package `parlando:game@5.0.0`, defined in [`parlando-game-sdk/wit/game.wit`](../../../parlando-game-sdk/wit/game.wit). WIT is the interface description language of the WebAssembly component model. The world has one exported interface, `mechanics`, with four functions:

| Function | Purpose |
| --- | --- |
| `describe() -> string` | Returns a JSON document that declares the schema of the eight payload types |
| `init(config, seed) -> result<frame, string>` | Creates the initial state from the configuration and the seed |
| `step(actor, action) -> result<transition, string>` | Applies an action or rejects it with a code |
| `restore(checkpoint) -> result<_, string>` | Restores a state from a checkpoint the component returned earlier |

A **frame** contains both role views, the completion if the game has ended, the metadata of the most recent transition, and an optional checkpoint. A **transition** contains a frame and an optional observation for each role. All payloads are byte strings in a compact MessagePack encoding that follows the declared schema. The component must not import anything from the host: it has no access to files, the network, the clock, or the environment.

## The schema and the encoding

`describe` returns a declaration for each of the eight payloads: `config`, `action`, `view_a`, `view_b`, `observation_a`, `observation_b`, `completion`, and `metadata`. Each declaration is a type descriptor such as `{"type": "u64"}` or a struct with named fields. The compact encoding represents a struct as an array of its field values in declaration order, and a tagged union as an array that starts with the variant number. The host uses the declarations to translate between the compact form, which the component sees, and the JSON form, which browsers, agents, and the research record see. The [component interface reference](../../reference/component-interface.md) specifies the descriptors and the encoding completely.

## Build and verify

Compile the component with your language's toolchain and the WIT bindings generator for that language, for example `wit-bindgen` for C. A toolchain that produces a core WebAssembly module rather than a component needs a wrapping step with `wasm-tools component new`.

Package the component with a manifest and the browser files as described in [Package a game](package-a-game.md), and validate it with:

```sh
parlando check --package dist/ID-VERSION.zip
```

A project manifest with a `component` field in place of the Python or Cargo fields lets `parlando test` run scenarios against a prebuilt component. The same requirements of determinism and side-effect-free rejection apply as for the SDKs. See [Write the game rules](write-the-game-rules.md#rules-that-make-sessions-reproducible).
