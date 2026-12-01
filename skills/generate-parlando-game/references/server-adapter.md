# Component mechanics

In Rust, implement `parlando_game_sdk::Game` on the type that owns one
session. Derive `GameValue` for types exchanged with the host and export
the game with `parlando_game_sdk::export!(YourGame)`. Use the scaffold to
check the exact types and signatures for the project's SDK release.

Declare `type ObservationA` and `type ObservationB` next to the views.
Use `()` for a role that never observes anything.

Implement `init` from the supplied configuration and seed, and validate the
acting `Role` and action in `step`. Return a stable `Rejection` code for an
expected rule violation. The host can reuse the instance immediately after
rejection, so validate before changing the game or advancing its RNG.
On success, `step` returns `Observed<Self::ObservationA, Self::ObservationB>`
(`use parlando_game_sdk::Observed`): `Observed::none()`, or
`Observed::none().with_b(observation)` and `.with_a(observation)` for the roles
that perceive something.

Compute complete role-specific views in `view_a` and `view_b`. A view is a
function of the state alone: what the role may know now. An observation is
what the role perceives of one accepted transition, so it can depend on the
action. Participants and agents never see the submitted action; the research
log keeps it. Do not add a last-action field to the state merely to display
it. Decide for each kind of action what each role perceives. A public action
produces an observation for the partner, such as "your partner added two
ticks". A private action produces none and must leave the partner's view
unchanged.

The host notifies the actor after every accepted action. It notifies the other
role only when the game returned an observation for it or its view changed;
otherwise that role receives nothing, neither a packet nor an agent wakeup.
A reconnecting participant restores only the current view, so anything it must
still see belongs in its view.

Return the shared terminal value from `completion`. Put role-private facts
in the corresponding final view. If the specification includes analysis
metadata, update or clear it on each accepted turn.

Test the visibility rules. Write unit tests that check, for each kind of
action, what each role observes and whether its view changed, and add
`notices: { a: …, b: … }` assertions to the scenarios. In a notices
assertion, `null` means the role is sent nothing, `{}` a notice without
observation, and `{ observation: … }` a notice with one. Notices cannot be
asserted on rejected steps.

Keep accepted transitions reproducible from the configuration, seed,
and accepted action sequence. Use optional paired checkpoint and restore
methods when appropriate. A checkpoint must capture all state required to
resume, including RNG state. Use the starter's `scenarios.yaml` syntax
and `parlando test` to check recovery in the compiled component.

For Python projects, use the generated typed
`Game[Config, Action, ViewA, ViewB, ObservationA, ObservationB, Completion, Metadata]`
class, whose `step` returns `Observed(a=None, b=None)` with an observation for
each role that perceives something. Export it with
`Mechanics = mechanics(YourGame)` and use the matching Python SDK from the
starter's instructions. The CLI builds it with `componentize-py` and
validates the same component contract. Both language paths produce the
same package layout.
