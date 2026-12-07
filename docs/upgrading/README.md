# Version upgrade notes

These notes describe the changes between releases that require action from those who run hosts or maintain games and agents. [Upgrade Parlando](../guides/run/upgrade-parlando.md) describes the general procedure; the repository's `CHANGELOG.md` lists all changes.

| Upgrade | What it requires |
| --- | --- |
| [0.7 to 0.8](0.7-to-0.8.md) | Port and rebuild every game, agent, and participant interface to observations; rename the Python packages; the host upgrades its databases from schema 17 to 19 automatically |
| [0.6 to 0.7](0.6-to-0.7.md) | Rebuild games as WebAssembly components; choose typed or speech communication per experiment; convert schema-16 databases offline |
