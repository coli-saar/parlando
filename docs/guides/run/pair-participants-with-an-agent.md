# Pair participants with an agent

In a **human–agent** experiment, each participant plays with an agent instead of another participant. The game, the interface, and the export are the same as in a human–human experiment; only the partner differs. This guide describes how to configure such an experiment and what to verify before opening intake. How to write the agent itself is described in [Write an agent](../agents/write-an-agent.md).

## How a human–agent session runs

When a participant enters a human–agent experiment, Parlando creates a session, creates a new agent for it, and starts the game as soon as the agent is ready. There is no waiting for a partner. **The participant always plays role A and the agent role B.** A game in which the agent should take the other role must be designed with the roles exchanged.

The agent receives role B's views, observations, and the participant's messages, exactly as a human in role B would. In a speech experiment, it receives the participant's transcribed utterances, and its messages are synthesized; see [Let agents converse in typed chat and speech](../agents/dialogue-and-speech.md).

## Configuration

In the experiment's **Configuration**, under **Players and agents**, set **Participant pairing** to **Human vs agent**. The section then shows the agent settings:

![The Players and agents section configured for the remote gRPC agent at http://127.0.0.1:50051.](../../images/screenshots/configuration-players-agent.png)

**Agent** lists the agents available for this game: **Remote gRPC agent**, which connects to an agent service over the network, and every local agent installed for the game. A local agent's settings appear below it as form fields defined by the agent.

For the remote agent:

- **Agent endpoint** is the address of the agent service, such as `http://127.0.0.1:50051`.
- **Remote configuration** is an optional YAML mapping that the agent receives as its settings. Use it for everything that distinguishes conditions of the agent, such as a model name, a prompt variant, or a strategy, so that it is recorded with the experiment. Do not put credentials here: every experimenter on the host can read the configuration.

For every agent:

- **Invalid-action limit** is the number of rejected actions after which Parlando stops calling the agent, 3 by default.
- **Random seed**, if set, is passed to every agent of the experiment as its seed. If it is empty, each session's agent receives a seed derived from the session. The seed in use is recorded either way.

In a configuration file, the same settings are:

```yaml
agents:
  mode: human_vs_agent
  human_vs_agent:
    factory: remote_grpc
    invalid_action_limit: 3
    config:
      endpoint: http://127.0.0.1:50051
      config_yaml: |
        model: llama3.1:8b
        temperature: 0
```

## Agents on another machine

A remote agent on the same machine as the host is reached over the loopback interface and needs no further configuration. An agent on another machine, such as a GPU server running a language model, must be reached securely, because the connection carries participants' messages:

1. Run the agent service behind HTTPS and use an `https://` endpoint.
2. Start the host with the environment variable `PARLANDO_REMOTE_AGENT_ALLOWED_HOSTS` set to the agent's host name (several names are separated by commas). The host refuses endpoints on other hosts.
3. Set the same secret value in `PARLANDO_REMOTE_AGENT_TOKEN` for both the host and the agent process. The host then authenticates itself to the agent, and the agent SDK rejects requests without the token.

The token is never stored in the experiment configuration or shown in the dashboard.

## Availability

A remote agent must be running whenever a participant may enter. If the host cannot reach the agent when a session starts, the session cannot begin, and the participant is shown the outcome *technical failure*. Start the agent before opening intake, keep it running under a process supervisor, and check it during data collection. Local agents run inside the host and need no separate service.

A single remote agent process serves all concurrent sessions of an experiment, up to 128 by default. The experiment's **Maximum active sessions** limits how many sessions run at once.

## Piloting

Pilot a human–agent experiment as described in [Pilot an experiment and open intake](pilot-and-open-intake.md), with one browser. In addition, check:

- that the agent's first message or move appears when the game starts, if it is meant to begin;
- the agent's behavior when you give an instruction it cannot follow, and when you make a move it does not expect;
- the session log with **Game/agent logs** selected, which shows the lines the agent wrote with its logger and any agent errors;
- what happens when you stop the agent service and enter again.

Before piloting with people, an [agent–agent run](../agents/evaluate-agents-without-participants.md) against a scripted partner tests the agent on many game instances at once.

## Agents in the export

In the export, the agent appears as a participant of `kind: agent` with an `agent_identity` that contains its `factory_id`, `agent_name`, `agent_version`, and the `configuration_fingerprint` of its settings. For a local agent, the host additionally records the digest of its component with the session. The remote agent's identity names the protocol, not your program, so include a version of your agent in its remote configuration if you will change it during a study.
