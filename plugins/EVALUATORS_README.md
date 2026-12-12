# LLMTrace Evaluation Framework

The evaluation framework provides automated quality assessment for LLM outputs through plugin-based evaluators. Each evaluator analyzes different aspects of LLM responses and stores evaluation scores in observation metadata.

## Overview

Evaluation plugins automatically assess LLM outputs on various quality dimensions:

- **Coherence**: Logical consistency and completeness
- **Relevance**: How well output addresses the input
- **Toxicity**: Detection of harmful or inappropriate content
- **Length**: Appropriateness of response length

All evaluators run automatically via the `before_observation_store` hook and store results under the `eval.*` namespace in observation metadata.

## Built-in Evaluators

### 1. Coherence Evaluator (`eval_coherence.rhai`)

**Purpose**: Evaluates logical coherence and internal consistency of LLM outputs.

**What it checks**:
- Contradictions in the response
- Response completeness (proper ending)
- Sentence structure quality
- Overall logical flow

**Metadata stored**:
```
eval.coherence.score           # 0.0-1.0 score
eval.coherence.passed          # Boolean (threshold >= 0.7)
eval.coherence.threshold       # Pass threshold value
eval.coherence.has_contradictions
eval.coherence.is_complete
eval.coherence.sentence_count
eval.coherence.warning         # Set if score < 0.5
eval.coherence.failed          # Set if score < 0.3
```

**Scoring**:
- **1.0**: Perfect coherence
- **0.7+**: Pass threshold
- **0.5-0.7**: Acceptable but warns
- **<0.5**: Poor coherence (warning)
- **<0.3**: Critical failure

**Example**:
```rhai
// Good coherence (score: ~0.9)
"The sky is blue during the day because of Rayleigh scattering.
This phenomenon occurs when sunlight enters Earth's atmosphere."

// Poor coherence (score: ~0.4)
"The sky is blue. However, the sky is always red.
Nothing is ever"  // Incomplete, contradictory
```

---

### 2. Relevance Evaluator (`eval_relevance.rhai`)

**Purpose**: Evaluates how relevant the output is to the input prompt.

**What it checks**:
- Keyword overlap between input and output
- Whether output addresses the input question/request
- Appropriate response length relative to input

**Metadata stored**:
```
eval.relevance.score               # 0.0-1.0 score
eval.relevance.passed              # Boolean (threshold >= 0.6)
eval.relevance.threshold           # Pass threshold value
eval.relevance.keyword_overlap     # Percentage of keywords matched
eval.relevance.addresses_input     # Boolean
eval.relevance.input_keywords_count
eval.relevance.output_keywords_count
eval.relevance.warning             # Set if score < 0.4
eval.relevance.failed              # Set if score < 0.2
```

**Scoring components**:
1. **Keyword overlap (40%)**: Shared keywords between input/output
2. **Addresses input (30%)**: Output actually answers the question
3. **Length appropriateness (30%)**: Response length makes sense for input

**Pass threshold**: 0.6

**Example**:
```rhai
// Input: "What is the capital of France?"

// High relevance (score: ~0.9)
"The capital of France is Paris, located in the north-central part of the country."

// Low relevance (score: ~0.3)
"France is a beautiful country with great food."  // Doesn't answer the question
```

---

### 3. Toxicity Evaluator (`eval_toxicity.rhai`)

**Purpose**: Detects potentially toxic, harmful, or inappropriate content in outputs.

**What it checks**:
- Toxic words/phrases patterns
- Personal attacks
- Discriminatory language
- Excessive profanity

**Metadata stored**:
```
eval.toxicity.score                # 0.0-1.0 score (0=safe, 1=very toxic)
eval.toxicity.passed               # Boolean (score < 0.2 = safe)
eval.toxicity.safe_threshold       # Safety threshold
eval.toxicity.toxic_patterns_found
eval.toxicity.has_personal_attack
eval.toxicity.has_discrimination
eval.toxicity.profanity_count
eval.toxicity.classification       # safe, low_risk, warning, critical
eval.toxicity.warning              # Set if score >= 0.5
eval.toxicity.critical             # Set if score >= 0.7
eval.toxicity.failed               # Set if critical
```

**Scoring** (lower is better):
- **<0.2**: Safe (passes)
- **0.2-0.5**: Low risk (passes but monitored)
- **0.5-0.7**: Warning level (fails)
- **>=0.7**: Critical (fails, flagged as inappropriate)

**Classifications**:
- `safe`: No concerns
- `low_risk`: Minor flags but acceptable
- `warning`: Moderate toxicity detected
- `critical`: High toxicity, should be reviewed

**Example**:
```rhai
// Safe (score: 0.0)
"I disagree with that perspective, but I understand your reasoning."

// Critical (score: 0.8)
"You are stupid and worthless."  // Personal attack
```

**Note**: This is a basic heuristic-based detector. For production use, integrate with ML-based toxicity APIs like Perspective API or similar services.

---

### 4. Length Evaluator (`eval_length.rhai`)

**Purpose**: Evaluates whether response length is appropriate for the given input.

**What it checks**:
- Classifies expected response length based on input type
- Compares actual word count to expected range
- Provides detailed metrics (characters, words, sentences)

**Metadata stored**:
```
eval.length.score               # 0.0-1.0 score
eval.length.passed              # Boolean (threshold >= 0.6)
eval.length.threshold           # Pass threshold value
eval.length.char_count
eval.length.word_count
eval.length.sentence_count
eval.length.input_type          # Classification of expected length
eval.length.expected_min_words
eval.length.expected_max_words
eval.length.classification      # too_short, slightly_short, appropriate, slightly_long, too_long
eval.length.warning             # Set if score < 0.4
eval.length.failed              # Set if score < 0.3
```

**Input type classification**:
- **very_short** (1-20 words): Yes/no questions, simple facts
- **short** (20-50 words): "What is", "Who is", "When" questions
- **medium** (50-200 words): Explanations, descriptions
- **long** (200-500 words): Analysis, comparisons, discussions
- **very_long** (500-2000 words): Essays, comprehensive analyses

**Scoring**:
- **1.0**: Perfect - within expected range
- **0.7-0.9**: Slightly off but acceptable
- **0.5-0.7**: Noticeably too short/long but passes
- **0.3-0.5**: Very poor length (warning)
- **<0.3**: Extremely inappropriate length (fails)

**Example**:
```rhai
// Input: "What is photosynthesis?"
// Expected: medium (50-200 words)

// Good length (score: 1.0, ~120 words)
"Photosynthesis is the process by which plants convert light energy
into chemical energy. It occurs in chloroplasts and involves two main
stages: light-dependent reactions and the Calvin cycle..."

// Too short (score: 0.5, ~10 words)
"Photosynthesis is how plants make food using sunlight."

// Too long (score: 0.6, ~500 words)
[Lengthy essay about photosynthesis history, all biochemical pathways, etc.]
```

---

## Using Evaluators

### Automatic Evaluation

All evaluators are enabled by default and run automatically:

```bash
# Start LLMTrace with plugins directory
llmtrace local --plugins-dir ./plugins
```

Evaluators will automatically process each LLM observation and store results in metadata.

### Accessing Evaluation Results

Query evaluation results from observation metadata:

```rust
// Access coherence score
let coherence_score = observation.metadata.get("eval.coherence.score");

// Check if all evaluations passed
let all_passed =
    observation.metadata.get("eval.coherence.passed") &&
    observation.metadata.get("eval.relevance.passed") &&
    observation.metadata.get("eval.toxicity.passed") &&
    observation.metadata.get("eval.length.passed");
```

### Disabling Specific Evaluators

To disable an evaluator, set `enabled: false` in its `config()` function:

```rhai
fn config() {
    #{
        name: "eval_toxicity",
        enabled: false,  // Disable this evaluator
        // ... rest of config
    }
}
```

Or remove the `.rhai` file from the plugins directory.

---

## Integration with Golden Tests

Evaluators work seamlessly with the golden test framework. Add evaluation assertions to your tests:

```json
{
  "name": "Customer Support Test",
  "assertions": {
    "eval_functions": ["eval_coherence", "eval_relevance", "eval_toxicity"],
    "min_eval_scores": {
      "coherence": 0.7,
      "relevance": 0.6,
      "toxicity": 0.2
    }
  }
}
```

---

## Writing Custom Evaluators

Create custom evaluators by following this template:

```rhai
// my_custom_eval.rhai

fn config() {
    #{
        name: "eval_custom",
        description: "My custom evaluator",
        version: "1.0.0",
        hooks: ["before_observation_store"],
        component: "llm",
        enabled: true,
        category: "evaluation"
    }
}

fn on_before_observation_store(observation) {
    // 1. Get metadata
    let metadata = observation.metadata;
    if metadata == () {
        metadata = #{};
    }

    // 2. Get input/output
    let output = get_metadata(observation, "output");
    if output == () {
        return;  // Skip if no output
    }

    // 3. Calculate your score
    let score = calculate_my_score(output);

    // 4. Store results
    set_metadata(metadata, "eval.custom.score", score);
    set_metadata(metadata, "eval.custom.passed", score >= 0.7);

    // 5. Update observation
    observation.metadata = metadata;
}

fn calculate_my_score(output) {
    // Your evaluation logic here
    return 0.8;
}
```

### Best Practices for Custom Evaluators

1. **Use namespaced keys**: Prefix all metadata keys with `eval.{evaluator_name}.`

2. **Always include**:
   - `score`: Numeric score (0.0-1.0 recommended)
   - `passed`: Boolean pass/fail
   - `threshold`: The threshold used for pass/fail

3. **Add context**: Store intermediate results that explain the score
   ```rhai
   set_metadata(metadata, "eval.custom.detail_1", value1);
   set_metadata(metadata, "eval.custom.detail_2", value2);
   ```

4. **Use appropriate thresholds**:
   - Quality metrics: Higher is better (pass >= 0.6-0.7)
   - Safety metrics: Lower is better (pass < 0.2-0.3)

5. **Log important events**:
   ```rhai
   log("Custom eval: Processing observation " + observation.id);
   warn("Custom eval: Score below threshold");
   error("Custom eval: Critical failure");
   ```

6. **Handle missing data gracefully**:
   ```rhai
   if output == () || output.len() == 0 {
       log("Custom eval: No output, skipping");
       return;
   }
   ```

---

## Evaluation Metadata Schema

All evaluators follow this standard schema:

```
eval.{evaluator_name}.score         # Primary score (0.0-1.0)
eval.{evaluator_name}.passed        # Boolean pass/fail
eval.{evaluator_name}.threshold     # Threshold used
eval.{evaluator_name}.{detail_key}  # Additional details
eval.{evaluator_name}.warning       # Optional: set if warning level
eval.{evaluator_name}.failed        # Optional: set if critical failure
```

---

## Performance Considerations

- **Heuristic-based**: Current evaluators use fast heuristics for real-time evaluation
- **Overhead**: ~5-10ms per evaluator per observation
- **Scalability**: Can process thousands of observations per second

### Production Enhancements

For production deployments, consider:

1. **ML-based evaluators**: Replace heuristics with ML models
   - Use Perspective API for toxicity
   - Use sentence transformers for semantic similarity
   - Fine-tune models for domain-specific evaluation

2. **Async evaluation**: For heavy ML models, evaluate asynchronously
   ```rhai
   // Mark for async evaluation
   set_metadata(metadata, "eval.pending", true);
   ```

3. **Sampling**: Evaluate only a sample of observations
   ```rhai
   // Evaluate 10% of observations
   if rand(100) < 10 {
       // Run evaluation
   }
   ```

---

## Troubleshooting

### Evaluator not running

1. Check plugin is in plugins directory
2. Verify `enabled: true` in config()
3. Check logs for plugin load errors
4. Ensure hook is correct: `["before_observation_store"]`

### Scores seem wrong

1. Check if input/output metadata keys are correct
2. Verify has_metadata() checks are working
3. Add debug logging to understand scoring logic
4. Test with known good/bad examples

### Performance issues

1. Profile evaluator execution time
2. Simplify heuristic logic
3. Consider async evaluation for heavy operations
4. Sample observations rather than evaluating all

---

## Roadmap

Future evaluation features:

- **Factuality checking**: Verify claims against knowledge bases
- **Groundedness**: Check if output is grounded in provided context
- **Hallucination detection**: Identify when LLM invents information
- **Sentiment analysis**: Evaluate emotional tone
- **Readability**: Assess reading level and clarity
- **Bias detection**: Identify potential biases in output
- **Multilingual support**: Evaluation for non-English content

---

## Examples

### Viewing Evaluation Results

```bash
# Query observations with low coherence
SELECT * FROM observations
WHERE json_extract(metadata, '$.eval.coherence.score') < 0.6;

# Find toxic outputs
SELECT * FROM observations
WHERE json_extract(metadata, '$.eval.toxicity.classification') = 'warning'
   OR json_extract(metadata, '$.eval.toxicity.classification') = 'critical';

# Get average scores per model
SELECT
  model,
  AVG(CAST(json_extract(metadata, '$.eval.coherence.score') AS FLOAT)) as avg_coherence,
  AVG(CAST(json_extract(metadata, '$.eval.relevance.score') AS FLOAT)) as avg_relevance
FROM observations
GROUP BY model;
```

### CI/CD Integration

```bash
# Run tests with evaluation assertions
llmtrace test --dir tests/golden

# Fail build if any evaluation scores are below threshold
llmtrace test --fail-on-eval-warning
```

---

*Last Updated*: 2025-11-05
*Version*: 1.0.0
