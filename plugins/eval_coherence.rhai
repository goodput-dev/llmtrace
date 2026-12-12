// Coherence Evaluator Plugin
// Evaluates the logical coherence and consistency of LLM responses

// Plugin configuration
fn config() {
    #{
        name: "eval_coherence",
        description: "Evaluates logical coherence and consistency of LLM outputs",
        version: "1.0.0",
        hooks: ["before_observation_store"],
        component: "llm",
        enabled: true,
        category: "evaluation"
    }
}

// Helper function to check if text contains contradictions
fn has_contradictions(text) {
    // Simple heuristic-based contradiction detection
    // In production, this would use an ML model

    let contradiction_patterns = [
        ["always", "never"],
        ["all", "none"],
        ["everything", "nothing"],
        ["yes", "no"],
        ["true", "false"],
        ["correct", "incorrect"],
        ["possible", "impossible"]
    ];

    let lower_text = text.to_lower();

    for pattern in contradiction_patterns {
        let first = pattern[0];
        let second = pattern[1];

        // Check if both contradicting terms appear in the text
        if lower_text.contains(first) && lower_text.contains(second) {
            // Simple distance check - if they appear close to each other, it might be a contradiction
            let first_pos = lower_text.index_of(first);
            let second_pos = lower_text.index_of(second);

            if first_pos != () && second_pos != () {
                let distance = if first_pos < second_pos {
                    second_pos - first_pos
                } else {
                    first_pos - second_pos
                };

                // If contradicting terms appear within 100 characters, flag it
                if distance < 100 {
                    return true;
                }
            }
        }
    }

    return false;
}

// Helper function to calculate sentence count
fn count_sentences(text) {
    let sentence_endings = [". ", "! ", "? ", ".\n", "!\n", "?\n"];
    let count = 0;

    for ending in sentence_endings {
        let pos = 0;
        loop {
            pos = text.index_of(ending, pos);
            if pos == () {
                break;
            }
            count += 1;
            pos += ending.len();
        }
    }

    // Add 1 if text doesn't end with punctuation
    if count == 0 && text.len() > 0 {
        count = 1;
    }

    return count;
}

// Helper function to check response completeness
fn is_complete(text) {
    if text.len() == 0 {
        return false;
    }

    // Check if response ends properly
    let trimmed = text.trim();
    let last_char = trimmed[trimmed.len() - 1];

    if last_char == "." || last_char == "!" || last_char == "?" || last_char == "\"" || last_char == ")" {
        return true;
    }

    return false;
}

// Calculate coherence score
fn calculate_coherence_score(text) {
    if text.len() == 0 {
        return 0.0;
    }

    let score = 1.0;

    // Penalty for contradictions
    if has_contradictions(text) {
        score -= 0.3;
    }

    // Penalty for incompleteness
    if !is_complete(text) {
        score -= 0.2;
    }

    // Penalty for very short responses (likely incomplete)
    if text.len() < 20 {
        score -= 0.2;
    }

    // Penalty for extremely long responses without structure
    let sentences = count_sentences(text);
    if text.len() > 1000 && sentences < 3 {
        score -= 0.15;
    }

    // Ensure score is between 0 and 1
    if score < 0.0 {
        score = 0.0;
    }

    return score;
}

// Hook function called before observation is stored
fn on_before_observation_store(observation) {
    log("Coherence evaluator: Processing observation " + observation.id);

    // Get metadata map
    let metadata = observation.metadata;
    if metadata == () {
        metadata = #{};
    }

    // Get output text from observation
    let output = "";
    if has_metadata(observation, "output") {
        output = get_metadata(observation, "output");
    } else if has_metadata(metadata, "output") {
        output = get_metadata(metadata, "output");
    } else {
        log("Coherence evaluator: No output found, skipping");
        return;
    }

    // Calculate coherence score
    let coherence_score = calculate_coherence_score(output);

    // Define thresholds
    let pass_threshold = 0.7;
    let warn_threshold = 0.5;

    // Determine if evaluation passed
    let passed = coherence_score >= pass_threshold;
    let warning = coherence_score < warn_threshold;

    // Store evaluation results with namespaced keys
    set_metadata(metadata, "eval.coherence.score", coherence_score);
    set_metadata(metadata, "eval.coherence.passed", passed);
    set_metadata(metadata, "eval.coherence.threshold", pass_threshold);

    // Add details about what was checked
    set_metadata(metadata, "eval.coherence.has_contradictions", has_contradictions(output));
    set_metadata(metadata, "eval.coherence.is_complete", is_complete(output));
    set_metadata(metadata, "eval.coherence.sentence_count", count_sentences(output));

    log("Coherence score: " + coherence_score + " (passed: " + passed + ")");

    // Add warning for low coherence
    if warning {
        warn("Low coherence score: " + coherence_score);
        set_metadata(metadata, "eval.coherence.warning", true);
    }

    // Fail evaluation for very low scores
    if coherence_score < 0.3 {
        set_metadata(metadata, "eval.coherence.failed", true);
        error("Coherence evaluation failed: score " + coherence_score + " below minimum");
    }

    // Update observation metadata
    observation.metadata = metadata;
}
