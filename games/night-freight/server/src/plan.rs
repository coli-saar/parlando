//! The executable plan: what the simulator runs.
//!
//! Players never write a [`Plan`]. They write time-anchored notes (see
//! [`crate::notes`]: Routing's trips, Freight's jobs), and
//! [`crate::notes::compile`] turns the pair into one `Plan`: per engine a list
//! of [`Stop`]s, each with a [`Depart`] condition, a list of [`Op`]s and, per
//! op, the earliest hour it may start. Scenario files also use this format for
//! disruption recoveries and tests.
//!
//! The simulator ([`crate::sim`]) relies on these guarantees only: `stops[0]`
//! of an engine is its current station, and `starts` is either empty (every op
//! may start at once) or parallel to `ops`.

use std::collections::BTreeMap;

use parlando_game_sdk::GameValue;
use serde::{Deserialize, Serialize};

use crate::world::{CarKind, Commodity, EngineId, OrderId, StationId};

/// Maximum car count in one operation.
pub const MAX_COUNT: u8 = 9;

/// When an engine leaves a stop. Owned by the Routing role.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize, GameValue)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Depart {
    /// Leave in the hour of arrival.
    #[default]
    Immediately,
    /// Leave when the clock is at or past `hour`.
    At {
        /// Hour of the day.
        hour: u8,
    },
    /// Leave `plus_hours` after the named engine is first present at this
    /// station at or after this engine's arrival.
    After {
        /// The engine to wait for.
        engine: EngineId,
        /// Hours to wait after it is present.
        plus_hours: u8,
    },
}

/// Which cars of a kind a `Couple` or `Uncouple` op applies to, by load.
///
/// `Any` is the default and matches every car of the kind; the engine takes
/// empty cars before loaded ones, and lowest car ids first within each group.
/// `Empty` and `Loaded` restrict the choice. A `Loaded` filter naming a
/// commodity that the car kind cannot carry never matches, so edits reject it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize, GameValue)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum LoadFilter {
    /// Cars with any load or none.
    #[default]
    Any,
    /// Only empty cars.
    Empty,
    /// Only cars loaded with this commodity.
    Loaded {
        /// The commodity the cars must carry.
        commodity: Commodity,
    },
}

impl LoadFilter {
    /// Whether a car with this load passes the filter.
    pub fn matches(&self, load: Option<Commodity>) -> bool {
        match self {
            LoadFilter::Any => true,
            LoadFilter::Empty => load.is_none(),
            LoadFilter::Loaded { commodity } => load == Some(*commodity),
        }
    }

    /// Whether this filter can match cars of `kind` at all.
    pub fn fits(&self, kind: CarKind) -> bool {
        match self {
            LoadFilter::Loaded { commodity } => commodity.car_kind() == kind,
            _ => true,
        }
    }
}

/// One cargo-handling step at a stop. Owned by the Freight role.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, GameValue)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Op {
    /// Couple `count` cars of the given kind and load filter from the yard.
    Couple {
        /// Car kind.
        kind: CarKind,
        /// Which cars qualify by load (default: any).
        #[serde(default)]
        load: LoadFilter,
        /// Number of cars.
        count: u8,
    },
    /// Uncouple `count` cars of the given kind and load filter into the yard.
    Uncouple {
        /// Car kind.
        kind: CarKind,
        /// Which cars qualify by load (default: any).
        #[serde(default)]
        load: LoadFilter,
        /// Number of cars.
        count: u8,
    },
    /// Load `count` empty cars on the engine from the station's stock.
    Load {
        /// What to load.
        commodity: Commodity,
        /// Number of cars.
        count: u8,
    },
    /// Run `count` cars through the station's factory.
    Process {
        /// Number of cars processed.
        count: u8,
    },
    /// Deliver loaded cars against an order.
    Deliver {
        /// The order.
        order: OrderId,
    },
}

/// One station visit in an engine's strip.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, GameValue)]
pub struct Stop {
    /// The station.
    pub station: StationId,
    /// Departure condition (route-owned).
    #[serde(default)]
    pub depart: Depart,
    /// Cargo steps, executed as soon as each is possible and its hour has come.
    #[serde(default)]
    pub ops: Vec<Op>,
    /// For each op, the earliest hour it may start. Empty means no restriction;
    /// otherwise parallel to `ops`.
    #[serde(default)]
    pub starts: Vec<u8>,
}

impl Stop {
    /// A stop at the station with default departure and no ops.
    pub fn at(station: &str) -> Self {
        Self {
            station: station.into(),
            depart: Depart::Immediately,
            ops: vec![],
            starts: vec![],
        }
    }

    /// The earliest hour at which op `index` may start.
    pub fn not_before(&self, index: usize) -> u8 {
        self.starts.get(index).copied().unwrap_or(0)
    }
}

/// A player's notes: one strip of stops per engine.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, GameValue)]
pub struct Plan {
    /// Stops per engine id. `stops[0]` is the engine's current station.
    pub engines: BTreeMap<String, Vec<Stop>>,
}

impl Plan {
    /// A plan in which every engine consists of only its current station.
    pub fn initial<'a>(engines: impl IntoIterator<Item = (&'a str, &'a str)>) -> Self {
        Self {
            engines: engines
                .into_iter()
                .map(|(id, station)| (id.to_string(), vec![Stop::at(station)]))
                .collect(),
        }
    }

    /// The station sequence of one engine.
    pub fn route(&self, engine: &str) -> Vec<&str> {
        self.engines
            .get(engine)
            .map(|stops| stops.iter().map(|s| s.station.as_str()).collect())
            .unwrap_or_default()
    }
}
