//! Debug Controller for stepwise debugging of LLM applications
//!
//! Handles breakpoints, pause/resume, and debug state management for the VS Code extension.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::{broadcast, RwLock};

/// Breakpoint location types
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum BreakpointLocation {
    /// Break on a specific function name
    Function { value: String },
    /// Break on observation type (e.g., "generation", "span")
    ObservationType { value: String },
    /// Break on source location
    Source { file: String, line: u32 },
}

/// When to break
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BreakOn {
    Before,
    After,
    Both,
}

/// A debug breakpoint
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Breakpoint {
    pub id: String,
    pub location: BreakpointLocation,
    pub condition: Option<String>,
    pub break_on: BreakOn,
    pub enabled: bool,
}

/// Context when execution is paused
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PausedContext {
    pub function_name: String,
    pub observation_type: String,
    pub input: serde_json::Value,
    pub output: Option<serde_json::Value>,
    pub parent_id: Option<String>,
    pub depth: u32,
    pub source_location: Option<SourceLocation>,
}

/// Source code location
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SourceLocation {
    pub file: String,
    pub line: u32,
    pub column: u32,
}

/// Debug commands from client (VS Code extension)
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum DebugCommand {
    /// Set a breakpoint
    SetBreakpoint(Breakpoint),
    /// Remove a breakpoint
    RemoveBreakpoint { id: String },
    /// Continue execution
    Continue { observation_id: Option<String> },
    /// Step over (complete current observation)
    StepOver { observation_id: String },
    /// Step into (enter nested observations)
    StepInto { observation_id: String },
    /// Modify input and retry observation
    ModifyAndRetry {
        observation_id: String,
        new_input: serde_json::Value,
    },
    /// Inspect an observation
    Inspect { observation_id: String },
    /// List all breakpoints
    ListBreakpoints,
}

/// Debug events sent to client
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum DebugEvent {
    /// Execution paused at breakpoint
    Paused {
        observation_id: String,
        trace_id: String,
        reason: String,
        breakpoint_id: Option<String>,
        phase: String,
        context: PausedContext,
    },
    /// Execution resumed
    Resumed { observation_id: String },
    /// Breakpoint was set successfully
    BreakpointSet { id: String, resolved: bool },
    /// List of all breakpoints
    BreakpointList { breakpoints: Vec<Breakpoint> },
    /// Observation completed
    ObservationComplete {
        observation_id: String,
        trace_id: String,
        output: serde_json::Value,
        metrics: ObservationMetrics,
    },
    /// Debug error
    DebugError {
        message: String,
        observation_id: Option<String>,
    },
}

/// Metrics for a completed observation
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ObservationMetrics {
    pub duration_ms: f64,
    pub input_tokens: Option<u32>,
    pub output_tokens: Option<u32>,
    pub cost: Option<f64>,
}

/// State for a paused observation
#[derive(Debug, Clone)]
struct PausedObservation {
    trace_id: String,
    context: PausedContext,
    breakpoint_id: Option<String>,
    phase: String,
}

/// Debug controller for managing breakpoints and debug state
pub struct DebugController {
    /// Registered breakpoints
    breakpoints: Arc<RwLock<HashMap<String, Breakpoint>>>,
    /// Currently paused observations
    paused_observations: Arc<RwLock<HashMap<String, PausedObservation>>>,
    /// Channel for sending events to clients
    event_tx: broadcast::Sender<DebugEvent>,
    /// Channel for commands to forward to shim
    command_tx: broadcast::Sender<DebugCommand>,
}

impl DebugController {
    /// Create a new debug controller
    pub fn new() -> Self {
        let (event_tx, _) = broadcast::channel(1000);
        let (command_tx, _) = broadcast::channel(1000);

        Self {
            breakpoints: Arc::new(RwLock::new(HashMap::new())),
            paused_observations: Arc::new(RwLock::new(HashMap::new())),
            event_tx,
            command_tx,
        }
    }

    /// Handle a debug command from the client
    pub async fn handle_command(&self, cmd: DebugCommand) -> Result<(), String> {
        match cmd {
            DebugCommand::SetBreakpoint(bp) => {
                let id = bp.id.clone();
                self.breakpoints.write().await.insert(id.clone(), bp);
                self.event_tx
                    .send(DebugEvent::BreakpointSet { id, resolved: true })
                    .ok();
            }

            DebugCommand::RemoveBreakpoint { id } => {
                self.breakpoints.write().await.remove(&id);
            }

            DebugCommand::Continue { ref observation_id } => {
                if let Some(obs_id) = observation_id {
                    self.paused_observations.write().await.remove(obs_id);
                    self.event_tx
                        .send(DebugEvent::Resumed {
                            observation_id: obs_id.clone(),
                        })
                        .ok();
                } else {
                    // Continue all paused observations
                    let mut paused = self.paused_observations.write().await;
                    for obs_id in paused.keys().cloned().collect::<Vec<_>>() {
                        self.event_tx
                            .send(DebugEvent::Resumed {
                                observation_id: obs_id.clone(),
                            })
                            .ok();
                    }
                    paused.clear();
                }
                // Forward to shim
                self.command_tx.send(cmd).ok();
            }

            DebugCommand::StepOver { ref observation_id } => {
                // Step over means continue this observation but break on the next one at same level
                self.paused_observations
                    .write()
                    .await
                    .remove(observation_id);
                self.event_tx
                    .send(DebugEvent::Resumed {
                        observation_id: observation_id.clone(),
                    })
                    .ok();
                self.command_tx.send(cmd).ok();
            }

            DebugCommand::StepInto { ref observation_id } => {
                // Step into means continue and break on the first nested observation
                self.paused_observations
                    .write()
                    .await
                    .remove(observation_id);
                self.event_tx
                    .send(DebugEvent::Resumed {
                        observation_id: observation_id.clone(),
                    })
                    .ok();
                self.command_tx.send(cmd).ok();
            }

            DebugCommand::ModifyAndRetry {
                ref observation_id,
                ref new_input,
            } => {
                // Forward to shim to retry with modified input
                self.command_tx
                    .send(DebugCommand::ModifyAndRetry {
                        observation_id: observation_id.clone(),
                        new_input: new_input.clone(),
                    })
                    .ok();
            }

            DebugCommand::Inspect { observation_id } => {
                // Return current state of observation
                let paused = self.paused_observations.read().await;
                if let Some(obs) = paused.get(&observation_id) {
                    self.event_tx
                        .send(DebugEvent::Paused {
                            observation_id,
                            trace_id: obs.trace_id.clone(),
                            reason: "inspect".to_string(),
                            breakpoint_id: obs.breakpoint_id.clone(),
                            phase: obs.phase.clone(),
                            context: obs.context.clone(),
                        })
                        .ok();
                } else {
                    self.event_tx
                        .send(DebugEvent::DebugError {
                            message: "Observation not found or not paused".to_string(),
                            observation_id: Some(observation_id),
                        })
                        .ok();
                }
            }

            DebugCommand::ListBreakpoints => {
                let bps: Vec<_> = self.breakpoints.read().await.values().cloned().collect();
                self.event_tx
                    .send(DebugEvent::BreakpointList { breakpoints: bps })
                    .ok();
            }
        }

        Ok(())
    }

    /// Check if we should break at this point
    /// Returns the breakpoint ID if a breakpoint matches
    pub async fn check_breakpoint(
        &self,
        function_name: &str,
        obs_type: &str,
        phase: &str,
    ) -> Option<String> {
        let breakpoints = self.breakpoints.read().await;

        for (id, bp) in breakpoints.iter() {
            if !bp.enabled {
                continue;
            }

            let location_matches = match &bp.location {
                BreakpointLocation::Function { value } => value == function_name,
                BreakpointLocation::ObservationType { value } => value == obs_type,
                BreakpointLocation::Source { .. } => false, // TODO: Implement source location matching
            };

            let phase_matches = match bp.break_on {
                BreakOn::Before => phase == "before",
                BreakOn::After => phase == "after",
                BreakOn::Both => true,
            };

            if location_matches && phase_matches {
                return Some(id.clone());
            }
        }

        None
    }

    /// Pause execution at a breakpoint
    pub async fn pause(
        &self,
        observation_id: String,
        trace_id: String,
        breakpoint_id: Option<String>,
        phase: String,
        context: PausedContext,
    ) {
        // Store paused state
        self.paused_observations.write().await.insert(
            observation_id.clone(),
            PausedObservation {
                trace_id: trace_id.clone(),
                context: context.clone(),
                breakpoint_id: breakpoint_id.clone(),
                phase: phase.clone(),
            },
        );

        // Send event to clients
        self.event_tx
            .send(DebugEvent::Paused {
                observation_id,
                trace_id,
                reason: "breakpoint".to_string(),
                breakpoint_id,
                phase,
                context,
            })
            .ok();
    }

    /// Subscribe to debug events
    pub fn subscribe_events(&self) -> broadcast::Receiver<DebugEvent> {
        self.event_tx.subscribe()
    }

    /// Subscribe to commands (for shim to receive)
    pub fn subscribe_commands(&self) -> broadcast::Receiver<DebugCommand> {
        self.command_tx.subscribe()
    }

    /// Get the event sender (for other components to send events)
    pub fn get_event_sender(&self) -> broadcast::Sender<DebugEvent> {
        self.event_tx.clone()
    }

    /// Check if any observations are paused
    pub async fn has_paused_observations(&self) -> bool {
        !self.paused_observations.read().await.is_empty()
    }

    /// Get all paused observation IDs
    pub async fn get_paused_observations(&self) -> Vec<String> {
        self.paused_observations
            .read()
            .await
            .keys()
            .cloned()
            .collect()
    }
}

impl Default for DebugController {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_set_breakpoint() {
        let controller = DebugController::new();

        let bp = Breakpoint {
            id: "bp1".to_string(),
            location: BreakpointLocation::Function {
                value: "my_function".to_string(),
            },
            condition: None,
            break_on: BreakOn::Both,
            enabled: true,
        };

        controller
            .handle_command(DebugCommand::SetBreakpoint(bp))
            .await
            .unwrap();

        // Check breakpoint was stored
        let breakpoints = controller.breakpoints.read().await;
        assert!(breakpoints.contains_key("bp1"));
    }

    #[tokio::test]
    async fn test_check_breakpoint() {
        let controller = DebugController::new();

        let bp = Breakpoint {
            id: "bp1".to_string(),
            location: BreakpointLocation::Function {
                value: "my_function".to_string(),
            },
            condition: None,
            break_on: BreakOn::Before,
            enabled: true,
        };

        controller
            .handle_command(DebugCommand::SetBreakpoint(bp))
            .await
            .unwrap();

        // Should match
        let result = controller
            .check_breakpoint("my_function", "generation", "before")
            .await;
        assert_eq!(result, Some("bp1".to_string()));

        // Should not match (wrong phase)
        let result = controller
            .check_breakpoint("my_function", "generation", "after")
            .await;
        assert_eq!(result, None);

        // Should not match (wrong function)
        let result = controller
            .check_breakpoint("other_function", "generation", "before")
            .await;
        assert_eq!(result, None);
    }

    #[tokio::test]
    async fn test_pause_and_continue() {
        let controller = DebugController::new();

        let context = PausedContext {
            function_name: "test".to_string(),
            observation_type: "generation".to_string(),
            input: serde_json::json!({"prompt": "test"}),
            output: None,
            parent_id: None,
            depth: 0,
            source_location: None,
        };

        // Pause
        controller
            .pause(
                "obs1".to_string(),
                "trace1".to_string(),
                Some("bp1".to_string()),
                "before".to_string(),
                context,
            )
            .await;

        assert!(controller.has_paused_observations().await);

        // Continue
        controller
            .handle_command(DebugCommand::Continue {
                observation_id: Some("obs1".to_string()),
            })
            .await
            .unwrap();

        assert!(!controller.has_paused_observations().await);
    }
}
