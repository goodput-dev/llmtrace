// Cost Calculator Plugin
// Estimates costs for LLM API calls based on model and token usage

// Plugin configuration
fn config() {
    #{
        name: "cost_calculator",
        description: "Calculates estimated costs for LLM API calls",
        version: "1.0.0",
        hooks: ["before_observation_store"],
        component: "llm",
        enabled: true
    }
}

// Pricing per 1M tokens (simplified pricing model)
fn get_model_pricing(model_name) {
    // Returns [input_price_per_1m, output_price_per_1m]

    if model_name.contains("gpt-4") {
        if model_name.contains("turbo") {
            return [10.0, 30.0];  // GPT-4 Turbo
        } else {
            return [30.0, 60.0];  // GPT-4
        }
    } else if model_name.contains("gpt-3.5") {
        return [0.5, 1.5];  // GPT-3.5 Turbo
    } else if model_name.contains("claude-3-opus") {
        return [15.0, 75.0];  // Claude 3 Opus
    } else if model_name.contains("claude-3-sonnet") {
        return [3.0, 15.0];  // Claude 3 Sonnet
    } else if model_name.contains("claude-3-haiku") {
        return [0.25, 1.25];  // Claude 3 Haiku
    }

    // Default pricing if model not recognized
    return [1.0, 3.0];
}

// Hook function called before observation is stored
fn on_before_observation_store(observation) {
    log("Cost calculator: Processing observation " + observation.id);

    // Get metadata map
    let metadata = observation.metadata;
    if metadata == () {
        metadata = #{};
    }

    // Get token counts - first try from token_counter plugin, then from observation usage fields
    let input_tokens = 0;
    let output_tokens = 0;

    if has_metadata(metadata, "tokens.input") {
        input_tokens = get_metadata(metadata, "tokens.input");
    } else if has_metadata(observation, "input_usage") {
        input_tokens = get_metadata(observation, "input_usage");
    }

    if has_metadata(metadata, "tokens.output") {
        output_tokens = get_metadata(metadata, "tokens.output");
    } else if has_metadata(observation, "output_usage") {
        output_tokens = get_metadata(observation, "output_usage");
    }

    if input_tokens == 0 && output_tokens == 0 {
        log("Cost calculator: No token usage data, skipping");
        return;
    }

    // Get model name from observation
    let model_name = "unknown";
    if has_metadata(observation, "model") {
        model_name = get_metadata(observation, "model");
    } else {
        log("Cost calculator: Model name not found, using default pricing");
    }

    // Get pricing for this model
    let pricing = get_model_pricing(model_name);
    let input_price_per_1m = pricing[0];
    let output_price_per_1m = pricing[1];

    // Calculate costs
    let input_cost = (input_tokens / 1000000.0) * input_price_per_1m;
    let output_cost = (output_tokens / 1000000.0) * output_price_per_1m;
    let total_cost = input_cost + output_cost;

    // Store with namespaced keys
    set_metadata(metadata, "cost.input_usd", input_cost);
    set_metadata(metadata, "cost.output_usd", output_cost);
    set_metadata(metadata, "cost.total_usd", total_cost);
    set_metadata(metadata, "cost.model", model_name);

    log("Cost estimate: $" + total_cost + " (" + model_name + ")");

    // Add warning for expensive calls
    if total_cost > 0.10 {
        warn("High cost observation: $" + total_cost);
        set_metadata(metadata, "cost.warning", true);
    }

    // Update observation metadata
    observation.metadata = metadata;
}
