// Cost Optimizer Plugin
// Analyzes observations and suggests cost optimizations

// Model costs (per 1K tokens) - approximate values
const MODEL_COSTS = #{
    "gpt-4": #{ input: 0.03, output: 0.06 },
    "gpt-4-turbo": #{ input: 0.01, output: 0.03 },
    "gpt-3.5-turbo": #{ input: 0.0005, output: 0.0015 },
    "claude-3-opus": #{ input: 0.015, output: 0.075 },
    "claude-3-sonnet": #{ input: 0.003, output: 0.015 },
    "claude-3-haiku": #{ input: 0.00025, output: 0.00125 },
};

// Calculate potential savings
fn calculate_savings(current_model, input_tokens, output_tokens) {
    let suggestions = [];

    // Get current cost
    let current_cost = 0.0;
    if MODEL_COSTS.contains(current_model) {
        let rates = MODEL_COSTS[current_model];
        current_cost = (input_tokens / 1000.0 * rates.input) +
                      (output_tokens / 1000.0 * rates.output);
    }

    // Compare with cheaper alternatives
    if current_model == "gpt-4" {
        let alt_cost = (input_tokens / 1000.0 * MODEL_COSTS["gpt-3.5-turbo"].input) +
                      (output_tokens / 1000.0 * MODEL_COSTS["gpt-3.5-turbo"].output);
        let savings = current_cost - alt_cost;
        let savings_pct = (savings / current_cost) * 100.0;

        suggestions.push(#{
            model: "gpt-3.5-turbo",
            savings: savings,
            savings_percent: savings_pct,
            message: `Switch to GPT-3.5 Turbo to save ${savings_pct}% (~$${savings} per request)`
        });
    }

    if current_model == "claude-3-opus" {
        let alt_cost = (input_tokens / 1000.0 * MODEL_COSTS["claude-3-sonnet"].input) +
                      (output_tokens / 1000.0 * MODEL_COSTS["claude-3-sonnet"].output);
        let savings = current_cost - alt_cost;
        let savings_pct = (savings / current_cost) * 100.0;

        suggestions.push(#{
            model: "claude-3-sonnet",
            savings: savings,
            savings_percent: savings_pct,
            message: `Switch to Claude 3 Sonnet to save ${savings_pct}% (~$${savings} per request)`
        });
    }

    suggestions
}

// Hook: called when an observation is stored
fn on_observation_stored(obs, ctx) {
    // Only process LLM generations with cost data
    if obs.total_cost == () || obs.total_cost <= 0.0 {
        return;
    }

    let cost_threshold = 0.05; // Alert for costs above $0.05
    if obs.total_cost > cost_threshold {
        log_warn(`[Cost Optimizer] High cost observation: ${obs.id} - $${obs.total_cost}`);

        // Check if we have usage data
        if obs.input_usage != () && obs.output_usage != () && obs.model != () {
            let suggestions = calculate_savings(
                obs.model,
                obs.input_usage,
                obs.output_usage
            );

            if suggestions.len() > 0 {
                log_info("[Cost Optimizer] Optimization suggestions:");
                for suggestion in suggestions {
                    log_info(`  - ${suggestion.message}`);
                }

                // Store suggestions as metadata
                set_metadata(
                    obs.trace_id,
                    `cost_suggestions_${obs.id}`,
                    to_json(suggestions)
                );
            }
        }
    }

    // Check for large prompts
    if obs.input_usage != () && obs.input_usage > 3000 {
        log_info(`[Cost Optimizer] Large input detected (${obs.input_usage} tokens)`);
        log_info("  - Consider prompt summarization or chunking");

        set_metadata(
            obs.trace_id,
            `prompt_optimization_${obs.id}`,
            "Consider summarization for large inputs"
        );
    }

    // Check for inefficient generation parameters
    if obs.model_parameters != () {
        let params = from_json(obs.model_parameters);
        if params.contains("max_tokens") && params.max_tokens > 2000 {
            log_info(`[Cost Optimizer] High max_tokens setting (${params.max_tokens})`);
            log_info("  - Consider reducing max_tokens if full output not needed");
        }
    }
}
