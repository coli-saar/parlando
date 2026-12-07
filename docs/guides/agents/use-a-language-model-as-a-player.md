# Use a language model as a player

A large language model can take one role in a Parlando game if it is wrapped in a remote agent. The agent translates between the two sides: it renders the role's view and the dialogue as a prompt, sends the prompt to the model, and turns the model's answer into a decision. Parlando does not include a model or prescribe a provider. This guide describes how to structure such an agent so that its behavior is valid within the game, responsive enough for participants, and documented well enough to be reported.

The example is [`games/pantry/agent/llm_builder.py`](../../../games/pantry/agent/llm_builder.py), a Pantry Builder that uses any endpoint compatible with the OpenAI chat-completions API. Local inference servers such as vLLM and Ollama provide such an endpoint, which makes it possible to run open-weight models on the institution's own hardware.

## What the model sees

The agent receives exactly what a human in the same role would receive: the role's views, its observations, and the partner's messages. The prompt should be built from these and from nothing else. Information that the role would not have, such as the Director's target in the case of the Builder, is not available to the agent in the first place, so the information asymmetry of the game also holds for the model.

The example keeps the dialogue as a list of turns and renders the current view and the dialogue into the user message:

```python
async def observe_message(self, sender, text):
    self.dialogue.append(("Director", text))
    self.pending = await self.ask_model()

async def ask_model(self) -> Decision:
    prompt = (
        f"Current shelf (slot 0 first, null is empty): {json.dumps(self.view['shelf'])}\n"
        f"Items you can place: {json.dumps(self.view['items'])}\n\n"
        "Dialogue so far:\n"
        + "\n".join(f"{speaker}: {text}" for speaker, text in self.dialogue)
    )
    ...
```

The system message describes the role and the answer format. Asking for a JSON object with an action and a message is a simple way to let the model both speak and act in one turn:

```text
Answer with one JSON object and nothing else:
{"action": ACTION or null, "message": "what you say to the Director" or null}
```

Because the agent forms the prompt from the view, the view should contain what the model needs in a readable form. If the game publishes a list of legal moves in the view, the model can choose from it, and the agent can check its choice against the same list.

## Validating the answer

A language model may produce malformed output or propose an action that the game does not allow. The rules reject illegal actions in any case, but every rejection counts toward the experiment's invalid-action limit, after which Parlando stops calling the agent and the participant is left without a partner until the session times out. It is therefore advisable to check the answer before acting on it:

```python
def parse(self, reply: str) -> Decision:
    try:
        answer = json.loads(reply[reply.index("{") : reply.rindex("}") + 1])
    except ValueError:
        return Decision(message="Sorry, could you say that again?")
    action, message = answer.get("action"), answer.get("message")
    if action is not None and not self.valid(action):
        self.log(f"discarded invalid action {action!r}")
        action = None
    return Decision(action=action, message=message or None)
```

When an action is nevertheless rejected, Parlando calls `decide` with the reason `action_rejected` and the game's rejection code. The example adds the rejection to the dialogue and asks the model again, which lets the model repair its move.

## Latency

Participants wait while the model generates. In a human–agent experiment, Parlando waits for each callback without a time limit, so the participant waits as long as the model does. Choose a model and a generation length that answer quickly, and set the HTTP timeout of the model request yourself so that the agent can respond with a fallback message instead of hanging.

The callbacks of a remote agent are coroutines, and one agent process serves all concurrent sessions. A blocking HTTP call would stall the other sessions while it waits. The example therefore runs the request in a worker thread:

```python
reply = await asyncio.to_thread(self.post, request)
```

An asynchronous HTTP client achieves the same.

## Configuration and reproducibility

Model calls are not reproducible in the way game sessions are: the same prompt may produce different answers across runs, model versions, and providers. What can be recorded is everything that determines the request. The agent therefore reads the model, its endpoint, the sampling temperature, and any prompt variant from its settings, which the experimenter enters as **Remote configuration** in the experiment configuration:

```yaml
endpoint: http://127.0.0.1:11434/v1/chat/completions
model: llama3.1:8b
temperature: 0
```

Parlando stores these settings with each configuration revision and records a fingerprint of them for every automated participant, so the export shows which sessions ran under which settings. The context's `seed` is recorded with the session and can be passed to providers that support seeded sampling.

The agent also writes each prompt and each raw reply to the session log with `context.logger.log`. These lines appear in the dashboard under **Game/agent logs** and make it possible to inspect what the model was given when it produced an unexpected utterance.

Credentials do not belong in the experiment configuration, which every experimenter on the host can read. The example reads an API key from the environment variable `LLM_API_KEY` of the agent process.

## Running the agent

```sh
LLM_API_KEY=... agent-env/bin/python agent/llm_builder.py
```

The agent listens on port 50053. Configure a human–agent experiment with the **Remote gRPC agent**, the endpoint `http://127.0.0.1:50053`, and the remote configuration above. Before piloting with people, let the agent play against the scripted Director in an [agent–agent run](evaluate-agents-without-participants.md): the run reveals malformed answers, invalid actions, and slow responses across many sessions at no cost in participant time.

## Speech

In a speech experiment, the agent receives the final transcript of each of the participant's utterances as a message, and Parlando synthesizes the agent's messages as speech. The agent itself is unchanged. [Let agents converse in typed chat and speech](dialogue-and-speech.md) describes the details, including the delay that transcription and synthesis add to each turn.
