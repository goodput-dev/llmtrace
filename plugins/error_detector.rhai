// Error Detector Plugin
// Detects and categorizes errors in observations

// Plugin configuration
fn config() {
    #{
        name: "error_detector",
        description: "Detects and categorizes errors in observations",
        version: "1.0.0",
        hooks: ["before_observation_store", "after_observation_complete"],
        component: (),  // Works for all components
        enabled: true
    }
}

// Detect error patterns in text
fn detect_error_type(text) {
    let text_lower = text.to_lower();

    if text_lower.contains("timeout") || text_lower.contains("timed out") {
        return "timeout";
    } else if text_lower.contains("rate limit") || text_lower.contains("429") {
        return "rate_limit";
    } else if text_lower.contains("authentication") || text_lower.contains("401") || text_lower.contains("403") {
        return "auth_error";
    } else if text_lower.contains("not found") || text_lower.contains("404") {
        return "not_found";
    } else if text_lower.contains("internal server") || text_lower.contains("500") || text_lower.contains("502") || text_lower.contains("503") {
        return "server_error";
    } else if text_lower.contains("invalid") || text_lower.contains("validation") {
        return "validation_error";
    } else if text_lower.contains("quota") || text_lower.contains("limit exceeded") {
        return "quota_exceeded";
    } else if text_lower.contains("connection") || text_lower.contains("network") {
        return "network_error";
    }

    return "unknown_error";
}

// Check if observation has error indicators
fn has_error_indicators(observation) {
    let metadata = observation.metadata;
    if metadata == () {
        return false;
    }

    // Check for error in metadata
    if has_metadata(metadata, "error") {
        return true;
    }

    if has_metadata(metadata, "status") {
        let status = get_metadata(metadata, "status");
        if status == "error" || status == "failed" {
            return true;
        }
    }

    // Check status code
    if has_metadata(metadata, "status_code") {
        let status_code = get_metadata(metadata, "status_code");
        if status_code >= 400 {
            return true;
        }
    }

    return false;
}

// Hook function called before observation is stored
fn on_before_observation_store(observation) {
    log("Error detector: Checking observation " + observation.id);

    // Get metadata map
    let metadata = observation.metadata;
    if metadata == () {
        metadata = #{};
    }

    let has_error = has_error_indicators(observation);

    if has_error {
        log("Error detected in observation " + observation.id);

        // Try to categorize the error
        let error_type = "unknown_error";
        let error_message = "";

        // Check observation status_message first
        if has_metadata(observation, "status_message") {
            error_message = get_metadata(observation, "status_message");
            error_type = detect_error_type(error_message);
        } else if has_metadata(metadata, "error") {
            error_message = get_metadata(metadata, "error");
            error_type = detect_error_type(error_message);
        } else if has_metadata(metadata, "error_message") {
            error_message = get_metadata(metadata, "error_message");
            error_type = detect_error_type(error_message);
        }

        // Store with namespaced keys
        set_metadata(metadata, "error.detected", true);
        set_metadata(metadata, "error.type", error_type);

        warn("Error detected: " + error_type);
    } else {
        set_metadata(metadata, "error.detected", false);
    }

    // Update observation metadata
    observation.metadata = metadata;
}

// Hook function called after observation is completed
fn on_after_observation_complete(observation) {
    // Get metadata map
    let metadata = observation.metadata;
    if metadata == () {
        return;
    }

    // Check if error was detected
    if has_metadata(metadata, "error.detected") {
        let has_error = get_metadata(metadata, "error.detected");

        if has_error {
            // Increment error counter (this would be stored in a separate analytics system)
            let error_type = get_metadata(metadata, "error.type");

            error("Observation completed with error: " + error_type);

            // Add error severity based on type
            let severity = "medium";
            if error_type == "server_error" || error_type == "timeout" {
                severity = "high";
            } else if error_type == "validation_error" {
                severity = "low";
            }

            // Store with namespaced key
            set_metadata(metadata, "error.severity", severity);

            // Update observation metadata
            observation.metadata = metadata;
        }
    }
}
