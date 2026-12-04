# Make a game configurable

Experiments often compare conditions that differ in a property of the task: the number of items, the size of a map, the amount of shared information, or a time limit. Building a separate package for each condition would multiply the artifacts to test and archive. Instead, a game declares a configuration type, and each experiment supplies values for it. This guide describes how configuration flows from the dashboard to the rules and how to design it.

## Declare the configuration

The configuration is the first of the game's eight declarations. Pantry's has one field:

```python
@dataclass(frozen=True)
class Config:
    slots: U8
```

```rust
#[derive(GameValue)]
pub struct Config {
    slots: u8,
}
```

The configuration can use the same types as any other declaration: nested records, lists, optional fields, and tagged unions. A game that needs no configuration declares an empty record, as Beacon Relay does.

## How values reach the rules

An experimenter enters the configuration as YAML under **Game configuration** in the experiment's **Configuration** tab. **Validate YAML** checks the text against the declared type, and **Save new revision** stores it as part of a new configuration revision. When a session starts, Parlando passes the configuration and the seed to `init`.

The dashboard's validation checks structure: field names, types, and the presence of required fields. It does not run `init`. Range checks and relationships between fields therefore belong in `init`, which can refuse a configuration by raising `Rejection` (Python) or returning an error (Rust). A refused configuration prevents every session from starting, so try each configuration in a local preview before opening intake.

A new experiment starts with the configuration `{}`. If your configuration has required fields, every experiment must set them. Optional fields with a sensible default in `init` make the game usable without configuration:

```python
@dataclass(frozen=True)
class Config:
    slots: U8 | None = None

# in init:
slots = config.slots if config.slots is not None else 3
```

## Configuration in the record

The configuration is part of the experiment's configuration revision, and every session records the revision under which it ran. The corpus export includes the configuration under `experiment.configuration`. Agent–agent runs specify configurations per scenario in the run file. See [Agent–agent run files](../../reference/agent-run-files.md).

## Credentials

The rules have no network access, so they never need credentials. Agents and server-side providers may. The **Game secrets** section of the experiment configuration and the provider credentials under **Game settings** hold them separately from the configuration, and their values are omitted from revisions and exports. See [Configure an experiment](../run/configure-an-experiment.md).

## Changing the configuration type

The configuration type belongs to a package. When a new package changes the type, configurations saved for the old type may no longer validate. Parlando keeps the experiment, and the next local preview shows whether the saved values still fit. If they do not, edit and save the configuration while the experiment is inactive. See [Update a game during a study](../run/update-a-game-during-a-study.md).
