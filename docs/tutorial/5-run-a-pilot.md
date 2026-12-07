# 5. Run a pilot

With a tested package, you can run Pantry the way participants will experience it. This chapter deploys the package to a host on your computer, creates an experiment, sets Pantry's configuration, and plays both roles in a local preview. Sessions in a local preview are recorded and can be inspected, but they are excluded from the research export, so a pilot never contaminates the data.

## Start a host and deploy the package

If the host from [Getting started](../getting-started.md) is not running, start it again from its directory:

```sh
cd ../parlando-host
parlando serve
```

Sign in at `http://localhost:8000/`. On the **Games** page, click **Drop a game or agent ZIP here**, choose `pantry/dist/pantry-0.1.0.zip`, and confirm with **Upload package**. You can also drag the file onto the box. The game appears in the list with its version and package revision.

![The Games page after uploading Pantry and Beacon Relay. Each row shows the game's name, ID, version, and the beginning of its package revision.](../images/screenshots/dashboard-games.png)

## Create and configure an experiment

Click the game ID `pantry` to open the game's dashboard. Choose **New experiment**, enter `pantry-pilot`, and choose **Create experiment**. The new experiment is inactive and has configuration revision 1.

![The game dashboard for Pantry with the new experiment pantry-pilot selected. The experiment is inactive, and the session list is empty.](../images/screenshots/experiment-created.png)

Open the **Configuration** tab. The defaults pair two people with typed chat, which is what this pilot needs. Pantry, however, requires a value for its `slots` setting, and without it the rules cannot start a session. Scroll to **Game configuration**, replace the content of **Game options** with:

```yaml
slots: 3
```

Choose **Validate YAML**. Parlando checks the text against the `Config` type declared in the rules and reports **Valid**. The check covers the structure of the configuration, not the range test in `init`: a value of `7` also validates, but every session would then fail to start. Choose **Save new revision** at the bottom of the page. The experiment now has configuration revision 2.

![The Game configuration section with slots set to 3 and the validation result Valid.](../images/screenshots/configuration-game-options.png)

The other sections of the configuration control timeouts, consent, communication, Prolific, the partner, and capacity. They are explained in [Configure an experiment](../guides/run/configure-an-experiment.md).

## Play both roles

Open **Start experiment** in the experiment header and choose **Start** next to **Local preview**. The experiment's status becomes **Testing**. Choose **Copy URL** to copy the participant URL, `http://127.0.0.1:8000/e/pantry~pantry-pilot/`.

Open the URL in two independent browser profiles and choose **Enter waiting room** in each. Parlando assigns the first participant to role A and the second to role B, and the game starts in both windows.

![The Director's screen at the start of a session. The target shelf shows a green tin, a blue tin, and a blue jar, and the conversation panel is still empty.](../images/screenshots/pantry-director-start.png)

Play a round. As the Director, describe the target. Try an ambiguous instruction such as "the green one" and see how it plays out. As the Builder, place the items and declare the shelf finished. Pay attention to the points that participants will find confusing: the instructions, the meaning of the highlighted slot, and the wording of rejected moves.

When the Builder finishes, both windows show the final screen with the result from `renderCompletion`.

## Inspect the session

Back in the dashboard, select the session in the **Sessions** list. The session overview shows the session's state, its purpose (**Testing**), how participants were recruited, why it ended, and the two participants with their pseudonymous labels. Below it, the **Session log** lists every message and action in order, with the time since the game started.

![The session overview and the beginning of the session log. Role A's messages are blue, role B's are orange, and actions appear as compact entries between the messages.](../images/screenshots/session-detail.png)

Choose **Replay** to step through the session as either player saw it. The replay is reconstructed from the seed and the recorded actions, using the same interface code as the live game. See [Replay and inspect sessions](../guides/data/replay-and-inspect-sessions.md).

Choose **Stop** in the experiment header to end the preview.

## Revise and redeploy

A pilot usually leads to changes. After editing the rules or the interface, run `parlando test` and `parlando build` again and upload the new ZIP in the same way. Parlando refuses to replace a game while one of its experiments is admitting participants, so stop the preview first. Experiments keep their configuration and continue with the new package.

## Next

[6. Add a practice partner](6-add-a-practice-partner.md)
