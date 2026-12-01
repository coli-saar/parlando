//! Deterministic counter guest for the host's headless experiment lifecycle tests.

#![cfg(target_arch = "wasm32")]

use parlando_game_sdk::{export, Game, GameValue, Observed, Rejection, Role};
use serde::Deserialize;

/// Validated scenario configuration.
#[derive(GameValue, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    target: u8,
}

/// Proposed increment. Zero rejects while the maximum traps. `PRIVATE_MARK` leaves the
/// shared count alone and adds a mark only the actor can see.
#[derive(GameValue, Deserialize)]
pub struct Action {
    amount: u8,
}

/// The amount that records a private mark instead of a public increment.
const PRIVATE_MARK: u8 = 100;

/// Role-safe counter view with the recipient's own private marks.
#[derive(GameValue)]
pub struct View {
    count: u8,
    role: &'static str,
    marks: u8,
}

/// Shared counter at completion.
#[derive(GameValue)]
pub struct Completion {
    count: u8,
}

/// Independent scenario state.
pub struct Counter {
    count: u8,
    target: u8,
    marks: [u8; 2],
}

impl Game for Counter {
    type Config = Config;
    type Action = Action;
    type ViewA<'a> = View;
    type ViewB<'a> = View;
    /// The amount of the partner's public increment.
    type ObservationA = u8;
    type ObservationB = u8;
    type Completion<'a> = Completion;
    type Metadata<'a> = ();

    /// Starts each scenario at zero with its configured goal.
    fn init(config: Config, _seed: u64) -> Result<Self, String> {
        Ok(Self {
            count: 0,
            target: config.target,
            marks: [0, 0],
        })
    }

    /// Applies a positive increment, which the partner observes, or a private mark, which
    /// nobody observes, and exposes separate rejection and trap paths.
    fn step(&mut self, actor: Role, action: Action) -> Result<Observed<u8, u8>, Rejection> {
        assert_ne!(action.amount, u8::MAX, "guest step failed");
        if action.amount == 0 {
            return Err(Rejection::new("zero_increment"));
        }
        if action.amount == PRIVATE_MARK {
            let marks = &mut self.marks[usize::from(actor == Role::B)];
            *marks = marks.saturating_add(1);
            return Ok(Observed::none());
        }
        self.count = self.count.saturating_add(action.amount);
        Ok(match actor {
            Role::A => Observed::none().with_b(action.amount),
            Role::B => Observed::none().with_a(action.amount),
        })
    }

    /// Reveals the count, the recipient's role and its own marks.
    fn view_a(&self) -> View {
        View {
            count: self.count,
            role: "A",
            marks: self.marks[0],
        }
    }

    /// Reveals the count, the recipient's role and its own marks.
    fn view_b(&self) -> View {
        View {
            count: self.count,
            role: "B",
            marks: self.marks[1],
        }
    }

    /// Reports completion as soon as the target is reached.
    fn completion(&self) -> Option<Completion> {
        (self.count >= self.target).then_some(Completion { count: self.count })
    }
}

export!(Counter);
