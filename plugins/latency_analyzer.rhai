// Latency Analyzer Plugin
// Analyzes observation latency and categorizes performance

// Plugin configuration
fn config() {
    #{
        name: "latency_analyzer",
        description: "Analyzes and categorizes observation latency",
        version: "1.0.0",
        hooks: ["before_observation_store"],
        component: (),  // Works for all components
        enabled: true
    }
}

// Hook function called before observation is stored
fn on_before_observation_store(observation) {
    log("Latency analyzer: Processing observation " + observation.id);

    // Get metadata map
    let metadata = observation.metadata;
    if metadata == () {
        metadata = #{};
    }

    // Check if we have start_time and end_time
    if !has_metadata(observation, "start_time") || !has_metadata(observation, "end_time") {
        // No end time yet, skip analysis
        return;
    }

    let start_time = get_metadata(observation, "start_time");
    let end_time = get_metadata(observation, "end_time");

    // Calculate duration in milliseconds
    let latency_ms = duration_ms(start_time, end_time);

    if latency_ms < 0 {
        error("Latency analyzer: Invalid duration (negative)");
        return;
    }

    // Categorize latency
    let category = "";
    let performance_score = 0;

    if latency_ms < 100 {
        category = "excellent";
        performance_score = 5;
    } else if latency_ms < 500 {
        category = "good";
        performance_score = 4;
    } else if latency_ms < 1000 {
        category = "fair";
        performance_score = 3;
    } else if latency_ms < 3000 {
        category = "slow";
        performance_score = 2;
    } else if latency_ms < 10000 {
        category = "very_slow";
        performance_score = 1;
    } else {
        category = "timeout_risk";
        performance_score = 0;
    }

    // Store with namespaced keys
    set_metadata(metadata, "latency.ms", latency_ms);
    set_metadata(metadata, "latency.category", category);
    set_metadata(metadata, "latency.score", performance_score);

    log("Latency: " + latency_ms + "ms (" + category + ")");

    // Add warnings for slow requests
    if performance_score <= 2 {
        warn("Slow observation detected: " + latency_ms + "ms");
        set_metadata(metadata, "latency.warning", true);
    }

    // Update observation metadata
    observation.metadata = metadata;
}
