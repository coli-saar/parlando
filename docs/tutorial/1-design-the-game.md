# 1. Design the game

Before writing code, it pays to state the game in the terms Parlando uses: two roles, a state, what each role sees, what each role can do, what each role notices of the other's actions, and when the game ends. These decisions determine both the rules you will implement and the data you will collect, because Parlando records exactly these quantities. This chapter makes the decisions for Pantry and explains the reasoning behind each.

## Roles

A Parlando game always has two roles, A and B. Pantry assigns them asymmetric functions. Role A, the Director, knows the goal. Role B, the Builder, can change the world. Neither can complete the task alone, so all coordination must pass through the conversation.

## State

The state is everything the rules need to decide what happens next. For Pantry, it consists of:

- the **target**, an ordered list of distinct items, one per slot;
- the **shelf**, an ordered list of the same length in which each slot holds an item or is empty;
- the number of **moves** the Builder has made; and
- whether the Builder has **finished**.

The number of slots is a parameter of the experiment, so that one game package can run conditions of different difficulty. Pantry accepts two to five slots. The target is drawn at random from the six items when the session starts.

## Views

A view is the part of the state that one role may see. The views are the game's most important design decision, because they define the information asymmetry.

The Director's view contains the target and the number of moves so far. The move count lets the Director see that the Builder is working without revealing what the Builder did.

The Builder's view contains the shelf and the list of available items. It does not contain the target.

Neither view contains the state's `finished` flag. The end of the game is reported separately, through the completion.

## Actions

Only the Builder acts. Pantry has three kinds of action:

- `place` puts an item into a slot. If the item is already in another slot, it moves.
- `clear` empties a slot.
- `finish` declares the shelf finished and ends the game. It is only legal when every slot is filled.

The Director has no actions. This is permitted: a role can participate in a game through conversation alone. The rules reject any action submitted by the Director.

Each illegal action receives a **rejection code**, a short string that the participant interface can show and that Parlando records. Pantry uses `director_cannot_act`, `invalid_slot`, `unknown_item`, `slot_empty`, `shelf_incomplete`, and `already_finished`.

## Observations

An observation is what a role notices about a single accepted action, beyond the change in its own view. Observations let you model perception separately from knowledge.

When the Builder places or clears an item, the Director observes the number of the slot that changed. The Director's interface highlights that slot. The Director therefore knows *where* the Builder acted but not *what* the Builder did, and must ask or rely on the Builder's report to find out. The Builder observes nothing, because the Director has no actions.

The observation is a separate design decision from the view. You could give the Director the full shelf in the view, which would remove the need for the Builder to report back, or give the Director no observation at all, which would leave the Director unaware of any activity except through the move count. Each choice changes what the players need to say.

## Completion and metadata

The completion is the shared result when the game ends. Pantry reports the number of correct slots, the number of slots, and the number of moves, together with the target and the final shelf. Parlando stores the completion with the session and shows it to both participants on the final screen.

Including the target in the completion is a decision about the data rather than about the game. The research export contains every action and message, but not the views, so the export alone does not reveal which arrangement the Director was describing. Any part of the state that the analysis needs must therefore be recorded explicitly. Once the game has ended, the target is no longer secret, and the completion is the natural place for it.

For the same reason, Pantry records **metadata** with every accepted action. Metadata is a value that the rules attach to a transition. It is stored in the research record and is not shown to either player. Pantry's metadata is the number of slots that match the target after the action. This lets the analysis determine, for every single move, whether it brought the shelf closer to the target.

## Randomness

The rules receive a seed from Parlando when the session starts. Pantry uses it to draw the target. Every other part of the game is deterministic. As a result, the same seed and the same sequence of accepted actions always yield the same session. Parlando relies on this to replay sessions.

## Summary

| Concept | Pantry |
| --- | --- |
| Configuration | `slots`: the number of shelf slots, 2 to 5 |
| Role A view | `target`, `builder_moves` |
| Role B view | `shelf`, `items` |
| Actions | `place {item, slot}`, `clear {slot}`, `finish` (Builder only) |
| Observation for A | `{slot}` after each Builder move |
| Observation for B | none |
| Completion | `correct`, `slots`, `moves`, `target`, `shelf` |
| Metadata per action | `correct_slots` |

## Next

[2. Write the rules](2-write-the-rules.md)
