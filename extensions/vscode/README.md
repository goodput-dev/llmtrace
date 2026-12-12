# LLMTrace VS Code Extension

Debug LLM applications with stepwise execution, breakpoints, and live trace visualization.

## Features

- **Live Trace Explorer**: Real-time visualization of traces and observations
- **Trace Details**: View input/output, metrics, costs, and token usage
- **Observation Hierarchy**: Navigate through nested observations
- **Status Indicators**: See running, completed, and error states

## Installation

### From Source

```bash
cd extensions/vscode
npm install
npm run compile
```

Then press F5 in VS Code to launch the extension in debug mode.

### Package for Installation

```bash
npm run package
code --install-extension llmtrace-0.1.0.vsix
```

## Usage

1. Start the LLMTrace collector:
   ```bash
   ./target/release/llmtrace local --storage ./traces.db --ui-port 8080
   ```

2. The extension will auto-connect to `http://localhost:8080`

3. Run your Python/TypeScript application with LLMTrace instrumentation

4. View traces in the LLMTrace sidebar panel

## Configuration

- `llmtrace.collectorUrl`: Collector URL (default: `http://localhost:8080`)
- `llmtrace.autoConnect`: Auto-connect on startup (default: `true`)

## Commands

- **LLMTrace: Connect to Collector** - Connect to the collector
- **LLMTrace: Disconnect** - Disconnect from collector
- **LLMTrace: Refresh Traces** - Refresh trace list
- **LLMTrace: Clear Traces** - Clear the trace view

## Development

```bash
# Install dependencies
npm install

# Compile
npm run compile

# Watch mode
npm run watch

# Package
npm run package
```

## Roadmap

- [ ] Debug Adapter Protocol (DAP) for stepwise debugging
- [ ] Breakpoints on @observe decorators
- [ ] Modify & retry observations
- [ ] CodeLens with inline metrics
- [ ] Input/output diff view
