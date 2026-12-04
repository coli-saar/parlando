# Cite Parlando

If you publish research that used Parlando, please cite the software and state the version you used. `parlando --version` prints the version of the command and of the host it runs.

```bibtex
@software{parlando,
  title   = {Parlando: A Platform for Dialogue-Game Experiments},
  author  = {{The Parlando developers}},
  year    = {2026},
  version = {0.8.0},
  url     = {https://github.com/coli-saar/parlando}
}
```

In the methods section, report at least

- the Parlando version;
- the game ID, version, and package revision of each game;
- for agents, the factory, version, and settings, or the commit of a remote agent's code;
- the configuration revision of each experiment from which sessions were analyzed.

[Record provenance and archive a study](guides/data/provenance-and-archiving.md) explains where to find these values.
