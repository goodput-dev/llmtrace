// Token Counter Plugin
// Counts tokens in LLM observations and adds namespaced metadata

// Plugin configuration
fn config() {
    #{
        name: "token_counter",
        description: "Counts tokens in LLM input/output and adds to metadata",
        version: "1.0.0",
        hooks: ["before_observation_store"],
        component: "llm",
        enabled: true
    }
}

// Hook function called before observation is stored
fn on_before_observation_store(observation) {
    log("Token counter: Processing observation " + observation.id);

    // Get metadata map (create if doesn't exist)
    let metadata = observation.metadata;
    if metadata == () {
        metadata = #{};
    }

    let input_tokens = 0;
    let output_tokens = 0;

    // Count input tokens if input exists
    if has_metadata(observation, "input") {
        let input = get_metadata(observation, "input");
        input_tokens = count_tokens_simple(input);
        log("Counted " + input_tokens + " input tokens");
    }

    // Count output tokens if output exists
    if has_metadata(observation, "output") {
        let output = get_metadata(observation, "output");
        output_tokens = count_tokens_simple(output);
        log("Counted " + output_tokens + " output tokens");
    }

    // Calculate total tokens
    let total_tokens = input_tokens + output_tokens;

    // Store with namespaced keys
    if input_tokens > 0 {
        set_metadata(metadata, "tokens.input", input_tokens);
    }
    if output_tokens > 0 {
        set_metadata(metadata, "tokens.output", output_tokens);
    }
    if total_tokens > 0 {
        set_metadata(metadata, "tokens.total", total_tokens);
        log("Total tokens: " + total_tokens);
    }

    // Update observation metadata
    observation.metadata = metadata;
}
