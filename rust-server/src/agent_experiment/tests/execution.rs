use super::*;

/// A pending agent callback becomes a finalized failure instead of wedging execution or resume.
#[tokio::test]
async fn callback_timeout_is_bounded_finalized_and_skipped_on_resume() {
    let temporary = TempDir::new().unwrap();
    let output = temporary.path().join("timeout-output");
    let yaml_path = temporary.path().join("timeout.yaml");
    let yaml = experiment_yaml(&output).replace("factory: tiny.agent", "factory: tiny.hanging");
    tokio::fs::write(&yaml_path, yaml).await.unwrap();
    let runner = || {
        ExperimentRunner::new(
            GameMetadata {
                id: "tiny".to_string(),
                name: "Tiny".to_string(),
                version: semver::Version::new(1, 0, 0),
                build_manifest: json!({"test": true}),
            },
            tiny_game(),
        )
        .unwrap()
        .agent(HangingStartFactory)
        .unwrap()
    };

    let first = tokio::time::timeout(Duration::from_secs(3), runner().run_yaml(&yaml_path))
        .await
        .expect("runner exceeded its outer test deadline")
        .unwrap();
    assert_eq!(first.failed, 1);
    let result_path = std::fs::read_dir(output.join("results"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let result: Value =
        serde_json::from_slice(&tokio::fs::read(result_path).await.unwrap()).unwrap();
    assert_eq!(result["status"], "failed");
    assert_eq!(result["failure_phase"], "start");
    assert_eq!(result["failure_role"], "A");
    assert!(result["diagnostic"].as_str().unwrap().contains("timed out"));

    let resumed = runner().run_yaml(&yaml_path).await.unwrap();
    assert_eq!(resumed.skipped, 1);
    assert_eq!(resumed.failed, 0);
}

/// Result and trace artifacts retain role-safe provenance without raw config or runner secrets.
#[tokio::test]
async fn result_artifacts_exclude_authoritative_config_and_secrets() {
    let temporary = TempDir::new().unwrap();
    let output = temporary.path().join("private-output");
    let yaml_path = temporary.path().join("private.yaml");
    tokio::fs::write(
        &yaml_path,
        experiment_yaml(&output).replace("trace: decisions", "trace: full"),
    )
    .await
    .unwrap();
    test_runner(Arc::new(Mutex::new(Vec::new())))
        .secret("unused", "sentinel-secret-value")
        .unwrap()
        .run_yaml(&yaml_path)
        .await
        .unwrap();

    let mut artifact_text = tokio::fs::read_to_string(output.join("run.json"))
        .await
        .unwrap();
    let mut results = Vec::new();
    for entry in std::fs::read_dir(output.join("results")).unwrap() {
        let text = tokio::fs::read_to_string(entry.unwrap().path())
            .await
            .unwrap();
        results.push(serde_json::from_str::<Value>(&text).unwrap());
        artifact_text.push_str(&text);
    }
    assert!(!artifact_text.contains("sentinel-secret-value"));
    assert!(!artifact_text.contains("\"target\":1"));
    assert!(artifact_text.contains("settings_fingerprint"));
    assert_eq!(results[0]["agents"][0]["role"], "A");
    assert_eq!(results[0]["agents"][1]["role"], "B");
}

/// Independent Wasm sessions each initialize a fresh counter for every expanded plan.
#[tokio::test]
async fn each_planned_session_starts_from_a_fresh_counter() {
    let temporary = TempDir::new().unwrap();
    let output = temporary.path().join("factory-output");
    let yaml_path = temporary.path().join("factory.yaml");
    tokio::fs::write(
        &yaml_path,
        experiment_yaml(&output).replace("seeds: [7]", "seeds: [7, 8]"),
    )
    .await
    .unwrap();
    let runner = ExperimentRunner::new(
        GameMetadata {
            id: "tiny".to_string(),
            name: "Tiny".to_string(),
            version: semver::Version::new(1, 0, 0),
            build_manifest: json!({"test": true}),
        },
        tiny_game(),
    )
    .unwrap()
    .agent(TinyAgentFactory {
        events: Arc::new(Mutex::new(Vec::new())),
        fail_role: None,
        increments: vec![1],
    })
    .unwrap();

    let summary = runner.run_yaml(&yaml_path).await.unwrap();
    assert_eq!(summary.planned, 2);
    assert_eq!(summary.completed, 2);
}

/// Fail-fast finalizes the first failure before returning and starts no later plan.
#[tokio::test]
async fn fail_fast_finalizes_only_the_first_failed_plan() {
    let temporary = TempDir::new().unwrap();
    let output = temporary.path().join("results-root");
    let yaml_path = temporary.path().join("fail-fast.yaml");
    let yaml = experiment_yaml(&output)
        .replace("seeds: [7]", "seeds: [7, 8, 9]")
        .replace("concurrency: 2", "concurrency: 3\n  fail_fast: true");
    tokio::fs::write(&yaml_path, yaml).await.unwrap();
    let events = Arc::new(Mutex::new(Vec::new()));
    let error = failing_test_runner(events.clone())
        .run_yaml(&yaml_path)
        .await
        .unwrap_err();
    assert!(error.to_string().contains("stopped after a failed session"));
    assert_eq!(
        events.lock().unwrap().as_slice(),
        ["create:A", "create:B", "shutdown:A"]
    );
    let results: Vec<_> = std::fs::read_dir(output.join("results")).unwrap().collect();
    assert_eq!(results.len(), 1);
    let bytes = std::fs::read(results[0].as_ref().unwrap().path()).unwrap();
    let result: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(result["status"], "failed");
    assert_eq!(result["game_seed"], 7);
}

/// A final move wins at the action limit. Otherwise an action cap, decision cap
/// or two consecutive yields each produces its own durable status and counts.
#[tokio::test]
async fn decision_loop_persists_the_cause_and_exact_counters() {
    for (target, action_limit, decision_limit, status, decisions) in [
        (1, 1, 1, "completed", 1),
        (2, 1, 4, "action_limit", 1),
        (2, 2, 2, "decision_limit", 2),
        (2, 2, 4, "quiescent", 3),
    ] {
        let temporary = TempDir::new().unwrap();
        let output = temporary.path().join("run");
        let yaml_path = temporary.path().join("experiment.yaml");
        let yaml = experiment_yaml(&output)
            .replace("target: 1", &format!("target: {target}"))
            .replace(
                "accepted_actions: 2",
                &format!("accepted_actions: {action_limit}"),
            )
            .replace("decisions: 4", &format!("decisions: {decision_limit}"));
        tokio::fs::write(&yaml_path, yaml).await.unwrap();
        let summary = test_runner(Arc::new(Mutex::new(Vec::new())))
            .run_yaml(yaml_path)
            .await
            .unwrap();
        let success = matches!(status, "completed" | "quiescent");
        assert_eq!(
            (summary.completed, summary.failed),
            (usize::from(success), usize::from(!success))
        );
        let path = std::fs::read_dir(output.join("results"))
            .unwrap()
            .next()
            .unwrap()
            .unwrap()
            .path();
        let result: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
        assert_eq!(result["status"], status);
        assert_eq!(result["decisions"], decisions);
        assert_eq!(result["accepted_actions"], 1);
        assert_eq!(result["completion"].is_object(), status == "completed");
    }
}

/// The runner uses role views from accepted steps and distinguishes rejections from faults.
#[tokio::test]
async fn game_step_rejections_and_faults_have_distinct_session_effects() {
    let temporary = TempDir::new().unwrap();
    let output = temporary.path().join("run");
    let yaml_path = temporary.path().join("experiment.yaml");
    let yaml = experiment_yaml(&output)
        .replace("target: 1", "target: 2")
        .replace("decisions: 4", "decisions: 5")
        .replace("trace: decisions", "trace: full");
    tokio::fs::write(&yaml_path, yaml).await.unwrap();
    let events = Arc::new(Mutex::new(Vec::new()));
    let summary = test_runner_with_increments(events.clone(), vec![0, 1, u8::MAX])
        .run_yaml(yaml_path)
        .await
        .unwrap();
    assert_eq!(summary.failed, 1);
    let path = std::fs::read_dir(output.join("results"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let result: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    assert_eq!(result["status"], "failed");
    assert_eq!(result["failure_phase"], "step");
    assert_eq!(result["failure_role"], "A");
    assert!(result["diagnostic"].as_str().unwrap().contains("wasm trap"));
    assert_eq!(result["decisions"], 5);
    assert_eq!(result["accepted_actions"], 1);
    assert_eq!(result["rejected_actions"], 1);
    let trace = result["trace"].as_array().unwrap();
    assert_eq!(trace.len(), 4);
    assert_eq!(trace[0]["rejection"]["code"], "zero_increment");
    assert_eq!(
        trace[1]["input"]["observation"],
        json!({"count": 0, "role": "B", "marks": 0})
    );
    assert_eq!(
        trace[2]["input"]["observation"],
        json!({"count": 0, "role": "A", "marks": 0})
    );
    assert_eq!(
        trace[3]["input"]["observation"],
        json!({"count": 1, "role": "B", "marks": 0})
    );
    assert_eq!(trace[1]["input"]["available_actions"], Value::Null);
    assert_eq!(trace[3]["input"]["available_actions"], Value::Null);
    assert_eq!(
        events.lock().unwrap().as_slice(),
        [
            "create:A",
            "create:B",
            "start:A",
            "start:B",
            "observe:A",
            "observe:B",
            "shutdown:A",
            "shutdown:B",
        ]
    );
}

/// YAML defaults preserve resume identity, while changing the execution policy starts a distinct run.
#[tokio::test]
async fn wasm_metering_yaml_controls_execution_and_resume() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("spec.yaml");
    let yaml = experiment_yaml(&dir.path().join("results"));
    let runner = || test_runner(Arc::new(Mutex::new(Vec::new())));
    tokio::fs::write(&path, &yaml).await.unwrap();
    assert_eq!(runner().run_yaml(&path).await.unwrap().completed, 1);
    let with_mode = |spec: &str, mode: &str| {
        spec.replace(
            "execution:",
            &format!("execution:\n  wasm_metering: {mode}"),
        )
    };

    tokio::fs::write(&path, with_mode(&yaml, "fuel"))
        .await
        .unwrap();
    assert_eq!(runner().run_yaml(&path).await.unwrap().skipped, 1);

    tokio::fs::write(&path, with_mode(&yaml, "none"))
        .await
        .unwrap();
    let mismatch = runner().run_yaml(&path).await.unwrap_err();
    assert!(format!("{mismatch:#}").contains("different experiment specification"));

    let fresh = experiment_yaml(&dir.path().join("unmetered"));
    tokio::fs::write(&path, with_mode(&fresh, "none"))
        .await
        .unwrap();
    assert_eq!(runner().run_yaml(&path).await.unwrap().completed, 1);

    tokio::fs::write(&path, with_mode(&yaml, "invalid"))
        .await
        .unwrap();
    let invalid = runner().run_yaml(&path).await.unwrap_err();
    assert!(format!("{invalid:#}").contains("unknown variant"));
}

/// The programmatic runner uses YAML instrumentation for both actual agent stores.
#[tokio::test]
async fn registered_agents_inherit_experiment_wasm_metering() {
    use crate::agent::wasm::{WasmAgentFactory, WasmAgentTelemetry};
    use crate::component::WasmMetering;

    let dir = TempDir::new().unwrap();
    for (mode, initial, expected, diagnostic) in [
        ("none", WasmMetering::Fuel, false, false),
        ("fuel", WasmMetering::None, true, false),
        ("diagnostic", WasmMetering::Fuel, true, true),
    ] {
        let yaml_metering = if diagnostic { "none" } else { mode };
        let yaml = experiment_yaml(&dir.path().join(mode)).replace(
            "execution:",
            &format!("execution:\n  wasm_metering: {yaml_metering}"),
        );
        let spec = serde_yaml::from_str::<ExperimentFile>(&yaml).unwrap();
        let game = tiny_game().with_metering(initial).unwrap();
        let telemetry = Arc::new(WasmAgentTelemetry::default());
        // Rebuild the policy with the SDK's counter_fixture example, componentize
        // the output with wasm-tools component new, then strip custom sections.
        let mut factory = WasmAgentFactory::from_bytes_with_metering(
            include_bytes!("counter-policy.wasm"),
            &game,
            initial,
        )
        .unwrap()
        .with_telemetry(telemetry.clone());
        if diagnostic {
            factory = factory.with_diagnostic_metering();
        }
        let runner = ExperimentRunner::new(
            GameMetadata {
                id: "tiny".to_owned(),
                name: "Tiny".to_owned(),
                version: semver::Version::new(1, 0, 0),
                build_manifest: json!({"test": true}),
            },
            game,
        )
        .unwrap()
        .agent(factory)
        .unwrap();
        assert_eq!(runner.run_file(spec).await.unwrap().completed, 1, "{mode}");
        assert_eq!(telemetry.store_fuel_modes(), vec![expected; 2], "{mode}");
    }
}

/// A combined headless response gives the two agents one delivery each.
#[tokio::test]
async fn combined_response_merges_chat_into_the_recipient_transition() {
    use crate::agents::{Decision, Delivery, Reason};

    struct CombinedAgent {
        role: PlayerRole,
        responses: u8,
        observations: Arc<Mutex<Vec<(PlayerRole, Delivery)>>>,
    }

    #[async_trait]
    impl Agent for CombinedAgent {
        /// Records the complete, role-specific delivery in a single call.
        async fn observe(&mut self, observation: Delivery) -> Result<()> {
            self.observations
                .lock()
                .unwrap()
                .push((self.role, observation));
            Ok(())
        }

        /// Tries an invalid combined response, then an accepted combined response.
        async fn decide(&mut self, reason: Reason) -> Result<Decision> {
            if self.role == PlayerRole::A && self.responses < 2 {
                let expected = if self.responses == 0 {
                    Reason::Scheduled
                } else {
                    Reason::ActionRejected("zero_increment".to_owned())
                };
                assert_eq!(reason, expected);
                let action = increment(self.responses);
                self.responses += 1;
                Ok(Decision {
                    action: Some(action),
                    message: Some("moving".to_owned()),
                    wakeup: None,
                })
            } else {
                Ok(Decision::default())
            }
        }
    }

    struct CombinedFactory(Arc<Mutex<Vec<(PlayerRole, Delivery)>>>);

    #[async_trait]
    impl AgentFactory for CombinedFactory {
        /// Reuses the settings-free test registration.
        fn definition(&self) -> AgentDefinition {
            AgentDefinition {
                id: "tiny.agent".to_owned(),
                name: "Combined response fixture".to_owned(),
                description: "Emits a combined response.".to_owned(),
                config_fields: Vec::new(),
            }
        }

        /// Creates a role-aware agent with shared observation records.
        async fn create(&self, context: AgentContext) -> Result<Box<dyn Agent + Send>> {
            Ok(Box::new(CombinedAgent {
                role: context.role,
                responses: 0,
                observations: self.0.clone(),
            }))
        }

        /// Identifies the combined fixture in result artifacts.
        fn identity(&self, _settings: &Value) -> Result<AgentIdentity> {
            Ok(AgentIdentity {
                name: "Combined".to_owned(),
                version: "1".to_owned(),
            })
        }
    }

    let temporary = TempDir::new().unwrap();
    let output = temporary.path().join("combined-output");
    let yaml_path = temporary.path().join("combined.yaml");
    tokio::fs::write(
        &yaml_path,
        experiment_yaml(&output)
            .replace("target: 1", "target: 2")
            .replace("decisions: 4", "decisions: 5"),
    )
    .await
    .unwrap();
    let observations = Arc::new(Mutex::new(Vec::new()));
    let report = ExperimentRunner::new(
        GameMetadata {
            id: "tiny".to_owned(),
            name: "Tiny".to_owned(),
            version: semver::Version::new(1, 0, 0),
            build_manifest: json!({"test": true}),
        },
        tiny_game(),
    )
    .unwrap()
    .agent(CombinedFactory(observations.clone()))
    .unwrap()
    .run_yaml(&yaml_path)
    .await
    .unwrap();
    assert_eq!(report.failed, 0);

    let observations = observations.lock().unwrap();
    assert_eq!(observations.len(), 2);
    for (role, observation) in observations.iter() {
        let transition = observation.transition.as_ref().unwrap();
        assert_eq!(
            transition.view.decode::<TinyObservation>().unwrap().role,
            role.as_str()
        );
        if *role == PlayerRole::A {
            assert!(observation.message.is_none());
        } else {
            let message = observation.message.as_ref().unwrap();
            assert_eq!(message.sender, PlayerRole::A);
            assert_eq!(message.text, "moving");
        }
    }
}

/// One delivery as an agent perceived it: role, observation amount, view, and whether the
/// transition accepted that agent's own action.
type Perceived = (PlayerRole, Option<u8>, Value, bool);

/// Plays scripted amounts from role A and records every transition either role perceives.
struct PerceptionAgent {
    role: PlayerRole,
    script: VecDeque<u8>,
    perceived: Arc<Mutex<Vec<Perceived>>>,
}

#[async_trait]
impl Agent for PerceptionAgent {
    /// Records the observation, view and own-action flag of each delivered transition.
    async fn observe(&mut self, delivery: crate::agents::Delivery) -> Result<()> {
        let transition = delivery.transition.unwrap();
        let observation = transition
            .observation
            .map(|value| value.decode::<u8>())
            .transpose()?;
        self.perceived.lock().unwrap().push((
            self.role,
            observation,
            transition.view.decode::<Value>()?,
            transition.own_action,
        ));
        Ok(())
    }

    /// Plays the next scripted amount, or yields once the script is exhausted.
    async fn respond(&mut self) -> Result<Option<AgentResponse>> {
        Ok(self
            .script
            .pop_front()
            .map(|amount| AgentResponse::action(increment(amount))))
    }
}

/// Creates [`PerceptionAgent`]s sharing one record.
struct PerceptionFactory(Arc<Mutex<Vec<Perceived>>>);

#[async_trait]
impl AgentFactory for PerceptionFactory {
    /// Reuses the settings-free tiny agent registration.
    fn definition(&self) -> AgentDefinition {
        AgentDefinition {
            id: "tiny.agent".to_owned(),
            name: "Perception fixture".to_owned(),
            description: "Records perceived transitions.".to_owned(),
            config_fields: Vec::new(),
        }
    }

    /// Role A plays a private mark and then a public increment of 3.
    async fn create(&self, context: AgentContext) -> Result<Box<dyn Agent + Send>> {
        Ok(Box::new(PerceptionAgent {
            role: context.role,
            script: if context.role == PlayerRole::A {
                VecDeque::from([100, 3])
            } else {
                VecDeque::new()
            },
            perceived: self.0.clone(),
        }))
    }

    /// Identifies the fixture in result artifacts.
    fn identity(&self, _settings: &Value) -> Result<AgentIdentity> {
        Ok(AgentIdentity {
            name: "Perception".to_owned(),
            version: "1".to_owned(),
        })
    }
}

/// A private mark reaches only its actor; a public increment reaches the partner as an
/// observation with its view; the actor perceives its own accepted actions, and no agent
/// ever receives an action.
#[tokio::test]
async fn headless_agents_perceive_only_notified_transitions() {
    let temporary = TempDir::new().unwrap();
    let yaml_path = temporary.path().join("perception.yaml");
    let yaml = experiment_yaml(&temporary.path().join("out"))
        .replace("target: 1", "target: 50")
        .replace("decisions: 4", "decisions: 8");
    tokio::fs::write(&yaml_path, yaml).await.unwrap();
    let perceived = Arc::new(Mutex::new(Vec::new()));
    let report = ExperimentRunner::new(
        GameMetadata {
            id: "tiny".to_owned(),
            name: "Tiny".to_owned(),
            version: semver::Version::new(1, 0, 0),
            build_manifest: json!({"test": true}),
        },
        tiny_game(),
    )
    .unwrap()
    .agent(PerceptionFactory(perceived.clone()))
    .unwrap()
    .run_yaml(&yaml_path)
    .await
    .unwrap();
    // The session ends at the two-action limit, before the target is reached.
    assert_eq!(report.planned, 1);

    let perceived = perceived.lock().unwrap();
    let a_view = |count, marks| json!({"count": count, "role": "A", "marks": marks});
    let b_view = |count| json!({"count": count, "role": "B", "marks": 0});
    assert_eq!(
        *perceived,
        [
            // A's private mark: acknowledged to A alone, B hears nothing.
            (PlayerRole::A, None, a_view(0, 1), true),
            // A's public increment: A sees only its view, B sees the amount and its view, and
            // only A's notices are flagged as accepting its own action.
            (PlayerRole::A, None, a_view(3, 1), true),
            (PlayerRole::B, Some(3), b_view(3), false),
        ]
    );
}
