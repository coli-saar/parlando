//! Deterministic assertions against a component and its recovery representation.

use anyhow::{ensure, Context, Result};
use parlando::{
    component::{ComponentValue, GameFrame, GameSession, LoadedGame, Step},
    PlayerRole,
};
use serde::Deserialize;
use serde_json::Value;
use std::{collections::HashSet, path::Path};

/// Complete expected game output at one committed frame.
#[derive(Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Frame {
    a: Value,
    b: Value,
    #[serde(default, deserialize_with = "present_completion")]
    completion: Option<Value>,
}

/// Distinguishes an explicit null completion from the absence of a result.
fn present_completion<'de, D: serde::Deserializer<'de>>(
    source: D,
) -> Result<Option<Value>, D::Error> {
    Value::deserialize(source).map(Some)
}

impl Frame {
    /// Takes a comparable snapshot of both views and the terminal result.
    fn capture(state: &GameFrame) -> Result<Self> {
        Ok(Self {
            a: serde_json::to_value(state.observation(PlayerRole::A))?,
            b: serde_json::to_value(state.observation(PlayerRole::B))?,
            completion: state.completion().map(serde_json::to_value).transpose()?,
        })
    }

    /// Compares both independently projected views and the terminal result.
    fn verify(&self, actual: &Self) -> Result<()> {
        for (role, expected, observed) in [
            (PlayerRole::A, &self.a, &actual.a),
            (PlayerRole::B, &self.b, &actual.b),
        ] {
            ensure!(
                observed == expected,
                "role {}: expected {expected}, got {observed}",
                role.as_str()
            );
        }
        ensure!(
            actual.completion == self.completion,
            "expected completion {:?}, got {:?}",
            self.completion,
            actual.completion
        );
        Ok(())
    }
}

/// What one role is sent about an accepted action: `None` when it perceives nothing.
#[derive(Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Notice {
    /// The game's observation for the role; absent when the game reported none.
    #[serde(default, deserialize_with = "present_completion")]
    observation: Option<Value>,
}

/// Expected notices for both roles after one accepted action.
#[derive(Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Notices {
    a: Option<Notice>,
    b: Option<Notice>,
}

impl Notices {
    /// Captures what the host would send each role, using the runtime's notification rule.
    fn capture(step: &Step, actor: PlayerRole) -> Result<Self> {
        let notice = |role| {
            step.notice(actor, role)
                .map(|notice| {
                    Ok::<_, anyhow::Error>(Notice {
                        observation: notice.observation.map(serde_json::to_value).transpose()?,
                    })
                })
                .transpose()
        };
        Ok(Self {
            a: notice(PlayerRole::A)?,
            b: notice(PlayerRole::B)?,
        })
    }

    /// Compares each role's expected notice with the one the host would send.
    fn verify(&self, actual: &Self) -> Result<()> {
        for (role, expected, observed) in [
            (PlayerRole::A, &self.a, &actual.a),
            (PlayerRole::B, &self.b, &actual.b),
        ] {
            ensure!(
                observed == expected,
                "role {} notice: expected {expected:?}, got {observed:?}",
                role.as_str()
            );
        }
        Ok(())
    }
}

/// A committed frame and its private transition data from one accepted action.
#[derive(Debug, PartialEq)]
struct Accepted {
    frame: Frame,
    notices: Notices,
    metadata: Option<Value>,
}

impl Accepted {
    /// Captures all observable outputs of an accepted action through the game trait.
    fn capture(step: &Step, actor: PlayerRole) -> Result<Self> {
        Ok(Self {
            frame: Frame::capture(&step.frame)?,
            notices: Notices::capture(step, actor)?,
            metadata: step.frame.transition_metadata(),
        })
    }

    /// Checks recovery and rejected actions leave subsequent accepted outputs equivalent.
    fn verify_control(&self, control: &Self) -> Result<()> {
        ensure!(
            self == control,
            "accepted output diverged from the uninterrupted control: expected {control:?}, got {self:?}"
        );
        Ok(())
    }
}

/// One action and its expected effect on the committed state.
///
/// `notices`, when given for an accepted action, states what each role is sent:
/// `null` for nothing, `{}` for a notice without observation, or `{observation: …}`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Turn {
    actor: PlayerRole,
    action: Value,
    #[serde(default)]
    reject: Option<String>,
    #[serde(default)]
    recover: bool,
    expect: Frame,
    #[serde(default)]
    notices: Option<Notices>,
}

/// A seeded component session with expected frames at start and after every attempt.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Scenario {
    name: String,
    seed: u64,
    config: Value,
    initial: Frame,
    steps: Vec<Turn>,
}

/// Parses all declarations before running individual scenarios.
pub(super) fn read(path: &Path) -> Result<Vec<Scenario>> {
    let input =
        std::fs::read(path).with_context(|| format!("reading scenario file {}", path.display()))?;
    let scenarios: Vec<Scenario> = serde_yaml::from_slice(&input)
        .with_context(|| format!("parsing scenario file {}", path.display()))?;
    let mut names = HashSet::new();
    for scenario in &scenarios {
        ensure!(
            !scenario.name.trim().is_empty() && names.insert(&scenario.name),
            "scenario names must be non-empty and unique"
        );
        ensure!(
            !scenario.steps.is_empty(),
            "scenario {:?} requires at least one action",
            scenario.name
        );
        ensure!(
            scenario
                .steps
                .iter()
                .all(|step| step.reject.is_none() || step.notices.is_none()),
            "scenario {:?}: notices apply only to accepted actions",
            scenario.name
        );
    }
    ensure!(
        !scenarios.is_empty(),
        "scenario file requires at least one scenario"
    );
    Ok(scenarios)
}

impl Scenario {
    /// Attaches the scenario identity to any assertion or execution failure.
    pub(super) fn run(&self, loaded_game: &LoadedGame) -> Result<()> {
        self.execute(loaded_game)
            .with_context(|| format!("scenario {:?}", self.name))
    }

    /// Applies each turn through the host's gameplay path and actively exercises restoration.
    fn execute(&self, loaded_game: &LoadedGame) -> Result<()> {
        let mut actual = Session::start(loaded_game, self)?;
        let mut control = Session::start(loaded_game, self)?;
        self.initial
            .verify(&Frame::capture(&actual.state)?)
            .context("initial frame")?;
        self.initial
            .verify(&Frame::capture(&control.state)?)
            .context("control initial frame")?;
        for (index, step) in self.steps.iter().enumerate() {
            step.apply(loaded_game, &mut actual, &mut control)
                .with_context(|| format!("step {}", index + 1))?;
        }
        Ok(())
    }
}

/// Keeps each engine cache paired with its own last committed state.
struct Session {
    game: GameSession,
    state: GameFrame,
}

impl Session {
    /// Initializes an independent execution from the scenario's seed and configuration.
    fn start(loaded_game: &LoadedGame, scenario: &Scenario) -> Result<Self> {
        let game = loaded_game.session();
        let state = game.init(
            &ComponentValue::from_typed(&scenario.config)?,
            scenario.seed,
        )?;
        Ok(Self { game, state })
    }

    /// Reloads the committed state into a fresh execution cache.
    fn recover(&mut self, loaded_game: &LoadedGame) -> Result<()> {
        let persisted = serde_json::to_vec(&self.state)?;
        let game = loaded_game.session();
        let state = serde_json::from_slice(&persisted)?;
        game.validate_replay_state(&state)?;
        *self = Self { game, state };
        Ok(())
    }

    /// Commits accepted actions while preserving the output metadata of that transition.
    fn attempt(
        &mut self,
        actor: PlayerRole,
        action: &ComponentValue,
    ) -> Result<std::result::Result<Accepted, parlando::ActionRejection>> {
        match self.game.step(&self.state, action, actor)? {
            Ok(step) => {
                let output = Accepted::capture(&step, actor)?;
                self.state = step.frame;
                Ok(Ok(output))
            }
            Err(rejection) => Ok(Err(rejection)),
        }
    }
}

impl Turn {
    /// Gives rejected actions and recovery only to the session under test.
    fn apply(
        &self,
        loaded_game: &LoadedGame,
        actual: &mut Session,
        control: &mut Session,
    ) -> Result<()> {
        if self.recover {
            actual.recover(loaded_game)?;
        }
        let action = ComponentValue::from_typed(&self.action)?;
        match (actual.attempt(self.actor, &action)?, &self.reject) {
            (Ok(output), None) => {
                let expected = control.attempt(self.actor, &action)?.map_err(|rejection| {
                    anyhow::anyhow!("control rejected the accepted action: {}", rejection.code)
                })?;
                output.verify_control(&expected)?;
                self.expect.verify(&output.frame)?;
                match &self.notices {
                    Some(notices) => notices.verify(&output.notices),
                    None => Ok(()),
                }
            }
            (Ok(_), Some(expected)) => {
                anyhow::bail!("expected rejection {expected:?}, action was accepted")
            }
            (Err(actual), None) => anyhow::bail!("unexpected rejection {:?}", actual.code),
            (Err(rejection), Some(expected)) => {
                ensure!(
                    &rejection.code == expected,
                    "expected rejection {expected:?}, got {:?}",
                    rejection.code
                );
                self.expect.verify(&Frame::capture(&actual.state)?)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A rejection can change the following metadata while leaving views and completion intact.
    #[test]
    fn control_comparison_rejects_metadata_only_divergence() {
        let frame = || Frame {
            a: Value::Null,
            b: Value::Null,
            completion: None,
        };
        let notices = || Notices { a: None, b: None };
        let control = Accepted {
            frame: frame(),
            notices: notices(),
            metadata: Some(Value::Bool(false)),
        };
        let actual = Accepted {
            frame: frame(),
            notices: notices(),
            metadata: Some(Value::Bool(true)),
        };
        assert!(actual.verify_control(&control).is_err());
    }

    /// Renders a scenario file for the counter fixture with the given notice declarations.
    ///
    /// Step one is a public increment by A; step two is A's private mark, which only A can see.
    fn counter_scenarios(public_notices: &str, private_notices: &str) -> String {
        format!(
            r#"
- name: counter
  seed: 1
  config: {{ target: 10 }}
  initial:
    a: {{ count: 0, role: A, marks: 0 }}
    b: {{ count: 0, role: B, marks: 0 }}
  steps:
    - actor: A
      action: {{ amount: 3 }}
      expect:
        a: {{ count: 3, role: A, marks: 0 }}
        b: {{ count: 3, role: B, marks: 0 }}
      notices: {public_notices}
    - actor: A
      action: {{ amount: 100 }}
      expect:
        a: {{ count: 3, role: A, marks: 1 }}
        b: {{ count: 3, role: B, marks: 0 }}
      notices: {private_notices}
"#
        )
    }

    /// Reads and runs scenario YAML against the counter fixture.
    fn run_counter(yaml: &str) -> Result<()> {
        let directory = tempfile::TempDir::new()?;
        let path = directory.path().join("scenarios.yaml");
        std::fs::write(&path, yaml)?;
        let game =
            LoadedGame::from_bytes(include_bytes!("../../agent_experiment/tests/headless.wasm"))?;
        for scenario in read(&path)? {
            scenario.run(&game)?;
        }
        Ok(())
    }

    /// Declared notices that match the host's notification rule pass.
    #[test]
    fn matching_notices_pass() {
        run_counter(&counter_scenarios(
            "{ a: {}, b: { observation: 3 } }",
            "{ a: {}, b: null }",
        ))
        .unwrap();
    }

    /// Scenarios that omit `notices` still run, without asserting on notifications.
    #[test]
    fn omitted_notices_are_not_checked() {
        run_counter(&counter_scenarios("null", "null")).unwrap();
    }

    /// A wrong observation, a missing notice, and a notice that should not exist all fail.
    #[test]
    fn mismatching_notices_fail() {
        for (public, private) in [
            ("{ a: {}, b: { observation: 4 } }", "{ a: {}, b: null }"),
            ("{ a: {}, b: {} }", "{ a: {}, b: null }"),
            ("{ a: {}, b: { observation: 3 } }", "{ a: {}, b: {} }"),
            ("{ a: {}, b: { observation: 3 } }", "{ a: null, b: null }"),
        ] {
            let error = run_counter(&counter_scenarios(public, private)).unwrap_err();
            assert!(
                format!("{error:#}").contains("notice: expected"),
                "{public} / {private}: {error:#}"
            );
        }
    }

    /// Declaring notices for a rejected step is refused when the file is read.
    #[test]
    fn notices_on_a_rejected_step_are_refused_at_parse_time() {
        let yaml = r#"
- name: rejected
  seed: 1
  config: { target: 10 }
  initial:
    a: { count: 0, role: A, marks: 0 }
    b: { count: 0, role: B, marks: 0 }
  steps:
    - actor: A
      action: { amount: 0 }
      reject: zero_increment
      expect:
        a: { count: 0, role: A, marks: 0 }
        b: { count: 0, role: B, marks: 0 }
      notices: { a: {}, b: null }
"#;
        let directory = tempfile::TempDir::new().unwrap();
        let path = directory.path().join("scenarios.yaml");
        std::fs::write(&path, yaml).unwrap();
        let error = read(&path)
            .err()
            .expect("notices on a rejection must be refused");
        assert!(error
            .to_string()
            .contains("notices apply only to accepted actions"));
    }
}
