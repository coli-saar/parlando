# Scenario files

A scenario file specifies runs of a game together with the output the game must produce. `parlando test` executes every scenario in the file named by `scenarios` in [`game.yaml`](manifests.md) and reports the first deviation. [Test a game](../guides/build/test-a-game.md) explains how scenarios are used during development; this page specifies the format as of Parlando 0.8.0.

## Structure

A scenario file is a YAML list of scenarios. Each scenario has the fields

| Field | Meaning |
| --- | --- |
| `name` | A non-empty name, unique in the file; used in error messages |
| `seed` | The session seed, an unsigned integer |
| `config` | The game configuration, as it would be entered in the dashboard |
| `initial` | The expected [frame](#frames) after the session has started |
| `steps` | A non-empty list of [steps](#steps) |

The file must contain at least one scenario. Unknown fields are rejected.

## Frames

A frame describes what each role sees at one point of a session:

| Field | Meaning |
| --- | --- |
| `a` | The view of role A, exactly as the game produces it |
| `b` | The view of role B |
| `completion` | The completion record. Omit it while the session is still running; give it, possibly as `null`, once the game has ended. |

Views and completions are compared as JSON values, so every field of the view must be listed. YAML anchors and aliases (`&name`, `*name`) avoid repeating unchanged views.

## Steps

Each step submits one action and states what must follow:

| Field | Required | Meaning |
| --- | --- | --- |
| `actor` | yes | `A` or `B` |
| `action` | yes | The action, in the JSON form that the participant interface sends |
| `expect` | yes | The expected frame after the step |
| `reject` | no | The rejection code the game must return. The frame must then be unchanged, so `expect` repeats the previous frame. |
| `notices` | no | What each role is sent about an accepted action (see below). Not allowed together with `reject`. |
| `recover` | no | If `true`, the session is first serialized and restored, as the host does after a restart of a session, before the action is applied |

`notices` has the fields `a` and `b`. Each is either absent or `null`, meaning the role is sent nothing about the action, or an object with an optional `observation`, the observation the role receives. `{}` therefore means that the role is notified without an observation; this is what the acting role receives. Notices are compared only when the field is given.

## What `parlando test` checks

For every scenario, `parlando test`

1. starts two independent sessions with the scenario's seed and configuration, and compares the initial frame of both with `initial`;
2. applies each step to both sessions. An accepted action must be accepted by both sessions with identical frames, notices, and transition metadata. This detects games whose output depends on anything but the seed and the actions, such as the system clock;
3. compares the frame with `expect`, the rejection code with `reject`, and the notices with `notices`;
4. for a step with `recover: true`, restores the first session from its serialized state before the step, and checks that it continues exactly like the uninterrupted second session.

Transition metadata, which the game may attach to an accepted action for the export, is not specified in the file, but it must be identical in both sessions.

## Example

From the Pantry game, a two-slot shelf in which role A's attempt to act and an early `finish` are rejected:

```yaml
- name: Builder fills a two-slot shelf after rejected moves
  seed: 0
  config: { slots: 2 }
  initial:
    a: &director0 { target: [blue tin, green tin], builder_moves: 0 }
    b: &empty
      shelf: [null, null]
      items: &items [red jar, red tin, blue jar, blue tin, green jar, green tin]
  steps:
    - actor: A
      action: { type: place, item: blue tin, slot: 0 }
      reject: director_cannot_act
      expect: { a: *director0, b: *empty }
    - actor: B
      action: { type: finish }
      reject: shelf_incomplete
      expect: { a: *director0, b: *empty }
    - actor: B
      action: { type: place, item: blue jar, slot: 0 }
      expect:
        a: { target: [blue tin, green tin], builder_moves: 1 }
        b: { shelf: [blue jar, null], items: *items }
      notices:
        a: { observation: { slot: 0 } }
        b: {}
    - actor: B
      action: { type: place, item: blue tin, slot: 0 }
      recover: true
      expect:
        a: { target: [blue tin, green tin], builder_moves: 2 }
        b: { shelf: [blue tin, null], items: *items }
    - actor: B
      action: { type: place, item: green tin, slot: 1 }
      expect:
        a: { target: [blue tin, green tin], builder_moves: 3 }
        b: { shelf: [blue tin, green tin], items: *items }
    - actor: B
      action: { type: finish }
      expect:
        a: { target: [blue tin, green tin], builder_moves: 3 }
        b: { shelf: [blue tin, green tin], items: *items }
        completion:
          correct: 2
          slots: 2
          moves: 3
          target: [blue tin, green tin]
          shelf: [blue tin, green tin]
```
