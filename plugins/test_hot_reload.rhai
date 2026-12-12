// Test plugin for hot reload functionality
// Version: 1.0

fn config() {
    #{
        name: "test_hot_reload",
        description: "Test plugin for hot reload - Version 1.0",
        version: "1.0",
        hooks: ["after_observation_create"],
        component: "llm",
        enabled: true
    }
}

fn on_after_observation_create(observation) {
    // Add a test metadata field
    set_metadata(observation.metadata, "test.hot_reload", "version_1.0");
    set_metadata(observation.metadata, "test.message", "Hello from plugin v1.0");
}
