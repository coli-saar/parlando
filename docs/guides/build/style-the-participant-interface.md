# Style the participant interface

The game's stylesheet determines the appearance of both the game and the screens that Parlando renders around it. Parlando's components come with neutral default styles and expose stable class names and CSS custom properties, so a game can give the entire experience a consistent look without replacing any components. This guide lists those hooks.

## Where styles live

The starter project's `client/index.html` links one stylesheet, for example `client/beacon.css`. Rename it for your game and edit it freely. It applies to the entry page, the waiting room, the game, and the final screen, since all of them are rendered into the same page. The default styles of the conversation widget are included with the client library.

## The waiting room and entry page

| Class | Element |
| --- | --- |
| `.parlando-waiting-room` | The waiting-room panel |
| `.parlando-waiting-countdown` | The countdown that shows how long the seat stays open |
| `.seat-grid` | The grid of the two seats in the starter's stylesheet |
| `.seat-ready` | Added to a seat whose participant is connected |
| `.parlando-decline-consent` | The button for declining consent |

![The Pantry entry page, styled by the game's stylesheet.](../../images/screenshots/participant-entry.png)

## The game surface and session tools

| Class | Element |
| --- | --- |
| `.parlando-game-surface` | The container into which `renderGame` renders |
| `.parlando-session-tools` | The panel with the session status and **Leave game** |
| `.parlando-leave-session` | The **Leave game** button |
| `.parlando-partner-reconnect` | The notice that a partner is reconnecting |
| `.parlando-idle-warning` | The warning before an idle session expires |
| `.parlando-session-outcome` | The final screen |
| `.parlando-game-completion` | The part of the final screen that `renderCompletion` fills |
| `.parlando-completion-code` | The Prolific completion code on the final screen |

The session tools accept the custom properties `--parlando-tools-background`, `--parlando-tools-border`, `--parlando-tools-color`, and `--parlando-tools-radius`.

## The conversation widget

The widget's root element has the class `.parlando-communication` and a `data-mode` attribute that is `typed` or `speech`. Inside it, `.parlando-communication-conversation` contains the messages, `.parlando-communication-message` each message, and `.parlando-communication-form` the text field and button. In speech mode, `.parlando-communication-controls` contains the microphone controls and `.parlando-communication-status` the status line.

The widget reads these custom properties:

| Property | Effect |
| --- | --- |
| `--parlando-communication-background` | Panel background |
| `--parlando-communication-border` | Panel border color |
| `--parlando-communication-color` | Text color |
| `--parlando-communication-radius` | Corner radius |
| `--parlando-communication-meter-color` | Color of the microphone level meter |

Scope overrides to the place where the widget appears, as in Pantry:

```css
.pantry-dialogue .parlando-communication {
  --parlando-communication-radius: .75rem;
  --parlando-communication-background: #f4f5eb;
  --parlando-communication-border: var(--line);
}
```

## Replay

The dashboard's replay wraps the game in `.parlando-replay`, with `.parlando-replay-controls` for the timeline and `.parlando-replay-surface` for the game. It accepts `--parlando-replay-background`, `--parlando-replay-border`, and `--parlando-replay-color`.

## Accessibility

Participants include people who navigate with the keyboard or use assistive technology. Keep the keyboard focus visible when you restyle buttons, and keep the mute state of the microphone clearly visible in speech experiments. Use real buttons for actions, give icon-only controls an `aria-label`, and announce changes that the player must notice, such as a rejected move or a partner's action, in an element with `role="status"` or `role="alert"`.
