import * as vscode from 'vscode';
import { CollectorClient } from './collector';

/**
 * Cached trace metrics for a function
 */
interface FunctionMetrics {
  functionName: string;
  callCount: number;
  avgLatency: number;
  totalCost: number;
  errorRate: number;
  lastUpdated: Date;
}

/**
 * CodeLens provider for LLMTrace
 *
 * Shows inline metrics above functions decorated with @observe, @generation, @span, etc.
 */
export class LLMTraceCodeLensProvider implements vscode.CodeLensProvider {
  private client: CollectorClient | undefined;
  private metricsCache: Map<string, FunctionMetrics> = new Map();
  private _onDidChangeCodeLenses: vscode.EventEmitter<void> = new vscode.EventEmitter<void>();
  public readonly onDidChangeCodeLenses: vscode.Event<void> = this._onDidChangeCodeLenses.event;

  // Decorator patterns to detect traced functions
  private readonly decoratorPatterns = [
    // Python decorators
    /@observe/,
    /@langfuse\.observe/,
    /@generation/,
    /@span/,
    /@llmtrace\.\w+/,
    // Python function with type hints
    /def\s+\w+\s*\([^)]*\)\s*->\s*(?:Observation|Generation|Span)/,
  ];

  // Function definition patterns
  private readonly functionPatterns = [
    // Python: async def function_name( or def function_name(
    /(?:async\s+)?def\s+(\w+)\s*\(/,
    // TypeScript/JavaScript: async function name( or function name(
    /(?:async\s+)?function\s+(\w+)\s*\(/,
    // Arrow function: const name = async ( or const name = (
    /(?:const|let|var)\s+(\w+)\s*=\s*(?:async\s+)?\(/,
  ];

  constructor() {
    // Refresh metrics periodically
    setInterval(() => {
      this.refreshMetrics();
    }, 30000); // Every 30 seconds
  }

  /**
   * Set the collector client
   */
  setClient(client: CollectorClient | undefined) {
    this.client = client;
    if (client) {
      this.refreshMetrics();
    } else {
      this.metricsCache.clear();
      this._onDidChangeCodeLenses.fire();
    }
  }

  /**
   * Provide CodeLens for a document
   */
  provideCodeLenses(
    document: vscode.TextDocument,
    _token: vscode.CancellationToken
  ): vscode.CodeLens[] | Thenable<vscode.CodeLens[]> {
    const codeLenses: vscode.CodeLens[] = [];

    // Only process Python and TypeScript/JavaScript files
    const supportedLanguages = ['python', 'typescript', 'javascript', 'typescriptreact', 'javascriptreact'];
    if (!supportedLanguages.includes(document.languageId)) {
      return codeLenses;
    }

    const text = document.getText();
    const lines = text.split('\n');

    for (let i = 0; i < lines.length; i++) {
      const line = lines[i];

      // Check if this line has a decorator
      const hasDecorator = this.decoratorPatterns.some(pattern => pattern.test(line));

      if (hasDecorator) {
        // Look at next few lines for function definition
        for (let j = i + 1; j < Math.min(i + 5, lines.length); j++) {
          const funcLine = lines[j];
          const functionName = this.extractFunctionName(funcLine);

          if (functionName) {
            const range = new vscode.Range(i, 0, i, line.length);
            const metrics = this.metricsCache.get(functionName);

            // Create CodeLens for metrics display
            if (metrics && metrics.callCount > 0) {
              codeLenses.push(
                new vscode.CodeLens(range, {
                  title: this.formatMetrics(metrics),
                  command: 'llmtrace.showFunctionDetails',
                  arguments: [functionName, metrics]
                })
              );
            } else {
              codeLenses.push(
                new vscode.CodeLens(range, {
                  title: `LLMTrace: No data`,
                  command: 'llmtrace.showFunctionDetails',
                  arguments: [functionName, null]
                })
              );
            }

            // Also add action buttons
            codeLenses.push(
              new vscode.CodeLens(range, {
                title: `View Traces`,
                command: 'llmtrace.viewFunctionTraces',
                arguments: [functionName]
              })
            );

            break;
          }
        }
      }
    }

    return codeLenses;
  }

  /**
   * Extract function name from a line
   */
  private extractFunctionName(line: string): string | null {
    for (const pattern of this.functionPatterns) {
      const match = line.match(pattern);
      if (match && match[1]) {
        return match[1];
      }
    }
    return null;
  }

  /**
   * Format metrics for display
   */
  private formatMetrics(metrics: FunctionMetrics): string {
    const parts: string[] = [];

    // Call count
    parts.push(`${metrics.callCount} calls`);

    // Average latency
    if (metrics.avgLatency > 0) {
      parts.push(`${this.formatDuration(metrics.avgLatency)} avg`);
    }

    // Total cost
    if (metrics.totalCost > 0) {
      parts.push(`$${metrics.totalCost.toFixed(4)}`);
    }

    // Error rate
    if (metrics.errorRate > 0) {
      parts.push(`${(metrics.errorRate * 100).toFixed(1)}% errors`);
    }

    return `LLMTrace: ${parts.join(' | ')}`;
  }

  /**
   * Format duration in human-readable form
   */
  private formatDuration(ms: number): string {
    if (ms < 1000) {
      return `${ms.toFixed(0)}ms`;
    } else if (ms < 60000) {
      return `${(ms / 1000).toFixed(1)}s`;
    } else {
      return `${(ms / 60000).toFixed(1)}m`;
    }
  }

  /**
   * Refresh metrics from the server
   */
  async refreshMetrics() {
    if (!this.client) {
      return;
    }

    try {
      // Query for function-level metrics
      const metrics = await this.client.getFunctionMetrics();

      // Update cache
      for (const metric of metrics) {
        this.metricsCache.set(metric.functionName, {
          ...metric,
          lastUpdated: new Date()
        });
      }

      // Trigger CodeLens refresh
      this._onDidChangeCodeLenses.fire();
    } catch (error) {
      console.error('Failed to refresh LLMTrace metrics:', error);
    }
  }

  /**
   * Clear all cached metrics
   */
  clear() {
    this.metricsCache.clear();
    this._onDidChangeCodeLenses.fire();
  }

  dispose() {
    this._onDidChangeCodeLenses.dispose();
  }
}

/**
 * Register CodeLens commands
 */
export function registerCodeLensCommands(
  context: vscode.ExtensionContext,
  client: () => CollectorClient | undefined
) {
  // Show function details
  context.subscriptions.push(
    vscode.commands.registerCommand(
      'llmtrace.showFunctionDetails',
      async (functionName: string, metrics: FunctionMetrics | null) => {
        if (!metrics) {
          vscode.window.showInformationMessage(
            `No trace data available for ${functionName}. Make sure the function has been called.`
          );
          return;
        }

        const panel = vscode.window.createWebviewPanel(
          'llmtraceFunctionDetails',
          `LLMTrace: ${functionName}`,
          vscode.ViewColumn.Beside,
          { enableScripts: true }
        );

        panel.webview.html = generateFunctionDetailsHtml(functionName, metrics);
      }
    )
  );

  // View function traces
  context.subscriptions.push(
    vscode.commands.registerCommand(
      'llmtrace.viewFunctionTraces',
      async (functionName: string) => {
        const c = client();
        if (!c) {
          vscode.window.showWarningMessage('Not connected to LLMTrace collector');
          return;
        }

        try {
          const traces = await c.searchTraces({ name: functionName, limit: 10 });

          if (traces.length === 0) {
            vscode.window.showInformationMessage(`No traces found for ${functionName}`);
            return;
          }

          // Show quick pick to select a trace
          const items = traces.map(t => ({
            label: t.name || t.id.substring(0, 8),
            description: new Date(t.created_at).toLocaleString(),
            detail: `ID: ${t.id}`,
            traceId: t.id
          }));

          const selected = await vscode.window.showQuickPick(items, {
            placeHolder: `Select a trace for ${functionName}`
          });

          if (selected) {
            // Open trace in webview
            vscode.commands.executeCommand('llmtrace.showTraceDetails', {
              type: 'trace',
              id: selected.traceId,
              name: selected.label,
              data: traces.find(t => t.id === selected.traceId)
            });
          }
        } catch (error) {
          vscode.window.showErrorMessage(`Failed to fetch traces: ${error}`);
        }
      }
    )
  );
}

/**
 * Generate HTML for function details panel
 */
function generateFunctionDetailsHtml(functionName: string, metrics: FunctionMetrics): string {
  const errorClass = metrics.errorRate > 0.1 ? 'error' : metrics.errorRate > 0 ? 'warning' : '';

  return `<!DOCTYPE html>
<html>
<head>
  <style>
    body {
      font-family: var(--vscode-font-family);
      padding: 20px;
      color: var(--vscode-foreground);
    }
    .header {
      font-size: 1.5em;
      margin-bottom: 20px;
      border-bottom: 1px solid var(--vscode-panel-border);
      padding-bottom: 10px;
    }
    .metrics-grid {
      display: grid;
      grid-template-columns: repeat(2, 1fr);
      gap: 20px;
      margin-bottom: 30px;
    }
    .metric-card {
      background: var(--vscode-editor-background);
      border: 1px solid var(--vscode-panel-border);
      border-radius: 8px;
      padding: 16px;
    }
    .metric-label {
      color: var(--vscode-descriptionForeground);
      font-size: 0.85em;
      margin-bottom: 4px;
    }
    .metric-value {
      font-size: 1.8em;
      font-weight: bold;
    }
    .metric-value.error {
      color: var(--vscode-errorForeground);
    }
    .metric-value.warning {
      color: var(--vscode-editorWarning-foreground);
    }
    .updated {
      color: var(--vscode-descriptionForeground);
      font-size: 0.8em;
      margin-top: 20px;
    }
    .actions {
      margin-top: 20px;
    }
    button {
      background: var(--vscode-button-background);
      color: var(--vscode-button-foreground);
      border: none;
      padding: 8px 16px;
      border-radius: 4px;
      cursor: pointer;
      margin-right: 8px;
    }
    button:hover {
      background: var(--vscode-button-hoverBackground);
    }
  </style>
</head>
<body>
  <div class="header">
    <code>${functionName}</code>
  </div>

  <div class="metrics-grid">
    <div class="metric-card">
      <div class="metric-label">Total Calls</div>
      <div class="metric-value">${metrics.callCount.toLocaleString()}</div>
    </div>

    <div class="metric-card">
      <div class="metric-label">Avg Latency</div>
      <div class="metric-value">${formatDurationHtml(metrics.avgLatency)}</div>
    </div>

    <div class="metric-card">
      <div class="metric-label">Total Cost</div>
      <div class="metric-value">$${metrics.totalCost.toFixed(4)}</div>
    </div>

    <div class="metric-card">
      <div class="metric-label">Error Rate</div>
      <div class="metric-value ${errorClass}">${(metrics.errorRate * 100).toFixed(1)}%</div>
    </div>
  </div>

  <div class="updated">
    Last updated: ${metrics.lastUpdated.toLocaleString()}
  </div>
</body>
</html>`;
}

function formatDurationHtml(ms: number): string {
  if (ms < 1000) {
    return `${ms.toFixed(0)}ms`;
  } else if (ms < 60000) {
    return `${(ms / 1000).toFixed(2)}s`;
  } else {
    return `${(ms / 60000).toFixed(1)}m`;
  }
}
