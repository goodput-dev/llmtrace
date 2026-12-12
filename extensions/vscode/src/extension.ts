import * as vscode from 'vscode';
import { CollectorClient } from './collector';
import { TraceExplorerProvider } from './traceExplorer';
import { LLMTraceCodeLensProvider, registerCodeLensCommands } from './codeLensProvider';
import { TraceDetailPanel, registerTraceDetailCommands } from './traceDetailPanel';
import { TraceTreeNode, Observation, Trace, DebugCommand, DebugBreakpoint, BreakpointLocation } from './types';

let client: CollectorClient | undefined;
let traceExplorer: TraceExplorerProvider | undefined;
let codeLensProvider: LLMTraceCodeLensProvider | undefined;
let statusBarItem: vscode.StatusBarItem;

export function activate(context: vscode.ExtensionContext) {
  console.log('LLMTrace extension activating...');

  // Create status bar item
  statusBarItem = vscode.window.createStatusBarItem(vscode.StatusBarAlignment.Left, 100);
  statusBarItem.text = '$(debug-disconnect) LLMTrace';
  statusBarItem.command = 'llmtrace.connect';
  statusBarItem.show();
  context.subscriptions.push(statusBarItem);

  // Create and register CodeLens provider
  codeLensProvider = new LLMTraceCodeLensProvider();
  context.subscriptions.push(
    vscode.languages.registerCodeLensProvider(
      [
        { language: 'python' },
        { language: 'typescript' },
        { language: 'javascript' },
        { language: 'typescriptreact' },
        { language: 'javascriptreact' }
      ],
      codeLensProvider
    )
  );

  // Register CodeLens commands
  registerCodeLensCommands(context, () => client);

  // Register trace detail commands
  registerTraceDetailCommands(context, () => client);

  // Register commands
  context.subscriptions.push(
    vscode.commands.registerCommand('llmtrace.connect', connect),
    vscode.commands.registerCommand('llmtrace.disconnect', disconnect),
    vscode.commands.registerCommand('llmtrace.refresh', refresh),
    vscode.commands.registerCommand('llmtrace.clearTraces', clearTraces),
    vscode.commands.registerCommand('llmtrace.showTraceDetails', showTraceDetails),
    vscode.commands.registerCommand('llmtrace.setBreakpoint', setBreakpoint),
    vscode.commands.registerCommand('llmtrace.setFunctionBreakpoint', setFunctionBreakpoint),
    vscode.commands.registerCommand('llmtrace.setObservationTypeBreakpoint', setObservationTypeBreakpoint),
    vscode.commands.registerCommand('llmtrace.refreshCodeLens', refreshCodeLens),
    vscode.commands.registerCommand('llmtrace.searchTraces', searchTraces),
    vscode.commands.registerCommand('llmtrace.shareTrace', shareTrace),
    vscode.commands.registerCommand('llmtrace.copyTraceId', copyTraceId),
    vscode.commands.registerCommand('llmtrace.openTraceInBrowser', openTraceInBrowser),
    vscode.commands.registerCommand('llmtrace.debugWithAi', debugWithAi)
  );

  // Auto-connect if enabled
  const config = vscode.workspace.getConfiguration('llmtrace');
  if (config.get('autoConnect')) {
    connect();
  }
}

async function connect() {
  const config = vscode.workspace.getConfiguration('llmtrace');
  const collectorUrl = config.get<string>('collectorUrl') || 'http://localhost:8080';

  try {
    statusBarItem.text = '$(sync~spin) LLMTrace: Connecting...';

    // Disconnect existing client
    if (client) {
      client.dispose();
    }

    // Create new client
    client = new CollectorClient(collectorUrl);

    // Set up connection status handler
    client.onConnectionChange((connected) => {
      if (connected) {
        statusBarItem.text = '$(debug-alt) LLMTrace: Connected';
        statusBarItem.backgroundColor = undefined;
      } else {
        statusBarItem.text = '$(debug-disconnect) LLMTrace: Disconnected';
        statusBarItem.backgroundColor = new vscode.ThemeColor('statusBarItem.warningBackground');
      }
    });

    // Connect
    await client.connect();

    // Create tree view provider
    traceExplorer = new TraceExplorerProvider(client);

    // Register tree view
    const treeView = vscode.window.createTreeView('llmtraceTraces', {
      treeDataProvider: traceExplorer,
      showCollapseAll: true
    });

    // Set client on CodeLens provider
    if (codeLensProvider) {
      codeLensProvider.setClient(client);
    }

    // Initial refresh
    await traceExplorer.refresh();

    vscode.window.showInformationMessage(`Connected to LLMTrace collector at ${collectorUrl}`);
  } catch (error) {
    statusBarItem.text = '$(error) LLMTrace: Error';
    statusBarItem.backgroundColor = new vscode.ThemeColor('statusBarItem.errorBackground');
    vscode.window.showErrorMessage(`Failed to connect to LLMTrace: ${error}`);
  }
}

function disconnect() {
  if (client) {
    client.dispose();
    client = undefined;
  }
  if (traceExplorer) {
    traceExplorer.clear();
  }
  if (codeLensProvider) {
    codeLensProvider.setClient(undefined);
  }
  statusBarItem.text = '$(debug-disconnect) LLMTrace';
  statusBarItem.backgroundColor = undefined;
  vscode.window.showInformationMessage('Disconnected from LLMTrace');
}

async function refresh() {
  if (traceExplorer) {
    await traceExplorer.refresh();
  } else {
    vscode.window.showWarningMessage('Not connected to LLMTrace collector');
  }
}

function clearTraces() {
  if (traceExplorer) {
    traceExplorer.clear();
  }
}

async function refreshCodeLens() {
  if (codeLensProvider) {
    await codeLensProvider.refreshMetrics();
    vscode.window.showInformationMessage('CodeLens metrics refreshed');
  } else {
    vscode.window.showWarningMessage('CodeLens provider not initialized');
  }
}

async function showTraceDetails(node: TraceTreeNode) {
  if (!client) {
    vscode.window.showWarningMessage('Not connected to LLMTrace collector');
    return;
  }

  // Use enhanced panel for traces
  if (node.type === 'trace') {
    const trace = node.data as Trace;
    // Get the extension URI from context - using a workaround
    const extensionUri = vscode.extensions.getExtension('llmtrace.llmtrace')?.extensionUri;
    if (extensionUri) {
      TraceDetailPanel.createOrShow(extensionUri, client, trace);
    } else {
      // Fallback to simple panel
      const panel = vscode.window.createWebviewPanel(
        'llmtraceDetails',
        `Trace: ${node.name}`,
        vscode.ViewColumn.One,
        { enableScripts: true }
      );
      panel.webview.html = generateTraceHtml(trace);
    }
    return;
  }

  // Create webview panel for observations
  const panel = vscode.window.createWebviewPanel(
    'llmtraceDetails',
    `Observation: ${node.name}`,
    vscode.ViewColumn.One,
    {
      enableScripts: true
    }
  );

  const observation = node.data as Observation;
  panel.webview.html = generateObservationHtml(observation);
}

function generateTraceHtml(trace: Trace): string {
  return `<!DOCTYPE html>
<html>
<head>
  <style>
    body { font-family: var(--vscode-font-family); padding: 20px; color: var(--vscode-foreground); }
    .header { font-size: 1.5em; margin-bottom: 20px; }
    .section { margin-bottom: 20px; }
    .label { color: var(--vscode-descriptionForeground); font-size: 0.9em; }
    .value { margin-top: 4px; }
    .metric { display: inline-block; margin-right: 20px; }
    .metric-value { font-size: 1.2em; font-weight: bold; }
    pre { background: var(--vscode-textCodeBlock-background); padding: 10px; border-radius: 4px; overflow: auto; }
    .tags { display: flex; gap: 8px; flex-wrap: wrap; }
    .tag { background: var(--vscode-badge-background); color: var(--vscode-badge-foreground); padding: 2px 8px; border-radius: 4px; font-size: 0.85em; }
  </style>
</head>
<body>
  <div class="header">Trace: ${trace.name || trace.id}</div>

  <div class="section">
    <div class="metric">
      <div class="label">Duration</div>
      <div class="metric-value">${trace.duration ? formatDuration(trace.duration) : 'Running...'}</div>
    </div>
    <div class="metric">
      <div class="label">Total Cost</div>
      <div class="metric-value">${trace.total_cost ? '$' + trace.total_cost.toFixed(4) : '-'}</div>
    </div>
    <div class="metric">
      <div class="label">Total Tokens</div>
      <div class="metric-value">${trace.total_tokens || '-'}</div>
    </div>
  </div>

  <div class="section">
    <div class="label">ID</div>
    <div class="value"><code>${trace.id}</code></div>
  </div>

  ${trace.environment ? `
  <div class="section">
    <div class="label">Environment</div>
    <div class="value">${trace.environment}</div>
  </div>
  ` : ''}

  ${trace.tags && trace.tags.length > 0 ? `
  <div class="section">
    <div class="label">Tags</div>
    <div class="tags">
      ${trace.tags.map(tag => `<span class="tag">${tag}</span>`).join('')}
    </div>
  </div>
  ` : ''}

  <div class="section">
    <div class="label">Created</div>
    <div class="value">${new Date(trace.created_at).toLocaleString()}</div>
  </div>
</body>
</html>`;
}

function generateObservationHtml(obs: Observation): string {
  return `<!DOCTYPE html>
<html>
<head>
  <style>
    body { font-family: var(--vscode-font-family); padding: 20px; color: var(--vscode-foreground); }
    .header { font-size: 1.5em; margin-bottom: 20px; }
    .type-badge { background: var(--vscode-badge-background); color: var(--vscode-badge-foreground); padding: 4px 12px; border-radius: 4px; font-size: 0.85em; margin-left: 10px; }
    .section { margin-bottom: 20px; }
    .label { color: var(--vscode-descriptionForeground); font-size: 0.9em; }
    .value { margin-top: 4px; }
    .metric { display: inline-block; margin-right: 20px; }
    .metric-value { font-size: 1.2em; font-weight: bold; }
    pre { background: var(--vscode-textCodeBlock-background); padding: 10px; border-radius: 4px; overflow: auto; max-height: 300px; }
    .error { color: var(--vscode-errorForeground); }
    .warning { color: var(--vscode-editorWarning-foreground); }
  </style>
</head>
<body>
  <div class="header">
    ${obs.name || obs.observation_type}
    <span class="type-badge">${obs.observation_type}</span>
  </div>

  <div class="section">
    <div class="metric">
      <div class="label">Duration</div>
      <div class="metric-value">${obs.duration ? formatDuration(obs.duration) : 'Running...'}</div>
    </div>
    ${obs.latency ? `
    <div class="metric">
      <div class="label">Latency</div>
      <div class="metric-value">${formatDuration(obs.latency)}</div>
    </div>
    ` : ''}
    ${obs.time_to_first_token ? `
    <div class="metric">
      <div class="label">TTFT</div>
      <div class="metric-value">${formatDuration(obs.time_to_first_token)}</div>
    </div>
    ` : ''}
    <div class="metric">
      <div class="label">Cost</div>
      <div class="metric-value">${obs.total_cost ? '$' + obs.total_cost.toFixed(4) : '-'}</div>
    </div>
  </div>

  ${obs.model ? `
  <div class="section">
    <div class="label">Model</div>
    <div class="value">${obs.model}</div>
  </div>
  ` : ''}

  ${obs.input_usage || obs.output_usage ? `
  <div class="section">
    <div class="metric">
      <div class="label">Input Tokens</div>
      <div class="metric-value">${obs.input_usage || 0}</div>
    </div>
    <div class="metric">
      <div class="label">Output Tokens</div>
      <div class="metric-value">${obs.output_usage || 0}</div>
    </div>
  </div>
  ` : ''}

  ${obs.level === 'ERROR' || obs.level === 'WARNING' ? `
  <div class="section">
    <div class="label ${obs.level === 'ERROR' ? 'error' : 'warning'}">${obs.level}</div>
    <div class="value">${obs.status_message || ''}</div>
  </div>
  ` : ''}

  ${obs.input ? `
  <div class="section">
    <div class="label">Input</div>
    <pre>${JSON.stringify(obs.input, null, 2)}</pre>
  </div>
  ` : ''}

  ${obs.output ? `
  <div class="section">
    <div class="label">Output</div>
    <pre>${JSON.stringify(obs.output, null, 2)}</pre>
  </div>
  ` : ''}

  <div class="section">
    <div class="label">ID</div>
    <div class="value"><code>${obs.id}</code></div>
  </div>
</body>
</html>`;
}

function formatDuration(ms: number): string {
  if (ms < 1000) {
    return `${ms.toFixed(0)}ms`;
  } else if (ms < 60000) {
    return `${(ms / 1000).toFixed(2)}s`;
  } else {
    const minutes = Math.floor(ms / 60000);
    const seconds = ((ms % 60000) / 1000).toFixed(0);
    return `${minutes}m ${seconds}s`;
  }
}

async function setBreakpoint() {
  const editor = vscode.window.activeTextEditor;
  if (!editor) {
    vscode.window.showWarningMessage('No active editor');
    return;
  }

  if (!client) {
    vscode.window.showWarningMessage('Not connected to LLMTrace collector');
    return;
  }

  const line = editor.selection.active.line;
  const lineText = editor.document.lineAt(line).text;

  // Check if this line has an @observe decorator or similar
  const hasDecorator = lineText.match(/@(?:langfuse\.)?observe|@llmtrace\.\w+|@generation|@span/);

  // Extract function name
  let functionName: string | undefined;

  if (hasDecorator) {
    // Look at next line for function definition
    const nextLine = editor.document.lineAt(line + 1).text;
    const funcMatch = nextLine.match(/(?:async\s+)?def\s+(\w+)|(?:async\s+)?function\s+(\w+)/);
    functionName = funcMatch?.[1] || funcMatch?.[2];
  } else {
    // Check current line for function definition
    const funcMatch = lineText.match(/(?:async\s+)?def\s+(\w+)|(?:async\s+)?function\s+(\w+)/);
    functionName = funcMatch?.[1] || funcMatch?.[2];
  }

  if (!functionName) {
    // Ask user for function name or observation type
    const input = await vscode.window.showInputBox({
      prompt: 'Enter function name or observation type to break on',
      placeHolder: 'e.g., my_function or generation'
    });
    if (!input) return;
    functionName = input;
  }

  // Determine breakpoint type
  const breakpointType = await vscode.window.showQuickPick(
    [
      { label: 'Function', description: 'Break on function name', value: 'function' },
      { label: 'Observation Type', description: 'Break on observation type (generation, span, etc.)', value: 'observation_type' }
    ],
    { placeHolder: 'Select breakpoint type' }
  );

  if (!breakpointType) return;

  // Send breakpoint command
  const breakpointId = `${editor.document.fileName}:${line}:${functionName}`;

  const location: BreakpointLocation = breakpointType.value === 'function'
    ? { type: 'function', value: functionName }
    : { type: 'observation_type', value: functionName };

  const command: DebugCommand = {
    type: 'SetBreakpoint',
    breakpoint: {
      id: breakpointId,
      location,
      breakOn: 'both',
      enabled: true
    }
  };

  client.sendDebugCommand(command);
  vscode.window.showInformationMessage(`Breakpoint set on ${breakpointType.label.toLowerCase()}: ${functionName}`);
}

async function setFunctionBreakpoint() {
  if (!client) {
    vscode.window.showWarningMessage('Not connected to LLMTrace collector');
    return;
  }

  const functionName = await vscode.window.showInputBox({
    prompt: 'Enter function name to break on',
    placeHolder: 'e.g., my_llm_call'
  });

  if (!functionName) return;

  const breakpointId = `func:${functionName}`;
  const command: DebugCommand = {
    type: 'SetBreakpoint',
    breakpoint: {
      id: breakpointId,
      location: { type: 'function', value: functionName },
      breakOn: 'both',
      enabled: true
    }
  };

  client.sendDebugCommand(command);
  vscode.window.showInformationMessage(`Breakpoint set on function: ${functionName}`);
}

async function setObservationTypeBreakpoint() {
  if (!client) {
    vscode.window.showWarningMessage('Not connected to LLMTrace collector');
    return;
  }

  const obsType = await vscode.window.showQuickPick(
    ['generation', 'span', 'event'],
    { placeHolder: 'Select observation type to break on' }
  );

  if (!obsType) return;

  const breakpointId = `obs:${obsType}`;
  const command: DebugCommand = {
    type: 'SetBreakpoint',
    breakpoint: {
      id: breakpointId,
      location: { type: 'observation_type', value: obsType },
      breakOn: 'both',
      enabled: true
    }
  };

  client.sendDebugCommand(command);
  vscode.window.showInformationMessage(`Breakpoint set on observation type: ${obsType}`);
}

async function searchTraces() {
  if (!client) {
    vscode.window.showWarningMessage('Not connected to LLMTrace collector');
    return;
  }

  // Show search input with multiple options
  const searchType = await vscode.window.showQuickPick(
    [
      { label: 'By Name', description: 'Search traces by name', value: 'name' },
      { label: 'By Environment', description: 'Filter by environment', value: 'environment' },
      { label: 'By User ID', description: 'Filter by user', value: 'user' },
      { label: 'Errors Only', description: 'Show only traces with errors', value: 'errors' },
      { label: 'Expensive', description: 'Traces with cost > $0.01', value: 'expensive' },
      { label: 'Custom Query', description: 'Enter custom search', value: 'custom' }
    ],
    { placeHolder: 'Select search type' }
  );

  if (!searchType) return;

  let traces: Trace[] = [];

  try {
    switch (searchType.value) {
      case 'name': {
        const name = await vscode.window.showInputBox({ prompt: 'Enter trace name to search' });
        if (!name) return;
        traces = await client.searchTraces({ name, limit: 50 });
        break;
      }
      case 'environment': {
        const env = await vscode.window.showQuickPick(
          ['development', 'staging', 'production'],
          { placeHolder: 'Select environment' }
        );
        if (!env) return;
        traces = await client.searchTraces({ environment: env, limit: 50 });
        break;
      }
      case 'user': {
        const userId = await vscode.window.showInputBox({ prompt: 'Enter user ID' });
        if (!userId) return;
        traces = await client.searchTraces({ userId, limit: 50 });
        break;
      }
      case 'errors':
        traces = await client.searchTraces({ error: true, limit: 50 });
        break;
      case 'expensive':
        traces = await client.searchTraces({ minCost: 0.01, limit: 50 });
        break;
      case 'custom': {
        const query = await vscode.window.showInputBox({
          prompt: 'Enter search query (name:value, env:value, etc.)'
        });
        if (!query) return;
        // Parse simple query format
        const parts = query.split(/\s+/);
        const options: any = { limit: 50 };
        for (const part of parts) {
          const [key, value] = part.split(':');
          if (key && value) {
            switch (key.toLowerCase()) {
              case 'name': options.name = value; break;
              case 'env': case 'environment': options.environment = value; break;
              case 'user': options.userId = value; break;
              case 'error': options.error = value === 'true'; break;
            }
          }
        }
        traces = await client.searchTraces(options);
        break;
      }
    }

    if (traces.length === 0) {
      vscode.window.showInformationMessage('No traces found');
      return;
    }

    // Show quick pick with results
    const items = traces.map(t => ({
      label: t.name || t.id.substring(0, 8),
      description: `${t.environment || 'default'} | ${t.created_at ? new Date(t.created_at).toLocaleString() : ''}`,
      detail: `ID: ${t.id}${t.total_cost ? ` | Cost: $${t.total_cost.toFixed(4)}` : ''}`,
      trace: t
    }));

    const selected = await vscode.window.showQuickPick(items, {
      placeHolder: `Found ${traces.length} traces`,
      matchOnDescription: true,
      matchOnDetail: true
    });

    if (selected && traceExplorer) {
      // Show trace details
      const node: TraceTreeNode = {
        type: 'trace',
        name: selected.trace.name || selected.trace.id,
        id: selected.trace.id,
        data: selected.trace,
        status: 'completed',
        children: []
      };
      showTraceDetails(node);
    }
  } catch (error) {
    vscode.window.showErrorMessage(`Search failed: ${error}`);
  }
}

async function shareTrace(node?: TraceTreeNode) {
  if (!client) {
    vscode.window.showWarningMessage('Not connected to LLMTrace collector');
    return;
  }

  let traceId: string;
  let traceName: string;

  if (node && node.type === 'trace') {
    const trace = node.data as Trace;
    traceId = trace.id;
    traceName = trace.name || trace.id;
  } else {
    // Ask for trace ID
    const input = await vscode.window.showInputBox({
      prompt: 'Enter trace ID to share'
    });
    if (!input) return;
    traceId = input;
    traceName = input;
  }

  // Ask for expiration
  const expiration = await vscode.window.showQuickPick(
    [
      { label: '1 hour', value: 1 },
      { label: '24 hours', value: 24 },
      { label: '7 days', value: 168 },
      { label: '30 days', value: 720 },
      { label: 'Never expire', value: undefined }
    ],
    { placeHolder: 'Select link expiration' }
  );

  if (expiration === undefined) return;

  try {
    const result = await client.createShareLink(traceId, {
      title: `Shared: ${traceName}`,
      expiresInHours: expiration.value
    });

    const shareUrl = `${client.getBaseUrl()}/share/${result.id}`;

    // Show options
    const action = await vscode.window.showInformationMessage(
      `Share link created for "${traceName}"`,
      'Copy Link',
      'Open in Browser'
    );

    if (action === 'Copy Link') {
      await vscode.env.clipboard.writeText(shareUrl);
      vscode.window.showInformationMessage('Share link copied to clipboard');
    } else if (action === 'Open in Browser') {
      vscode.env.openExternal(vscode.Uri.parse(shareUrl));
    }
  } catch (error) {
    vscode.window.showErrorMessage(`Failed to create share link: ${error}`);
  }
}

async function copyTraceId(node?: TraceTreeNode) {
  let traceId: string;

  if (node && node.type === 'trace') {
    const trace = node.data as Trace;
    traceId = trace.id;
  } else if (node && node.type === 'observation') {
    const obs = node.data as Observation;
    traceId = obs.trace_id || obs.id;
  } else {
    vscode.window.showWarningMessage('No trace selected');
    return;
  }

  await vscode.env.clipboard.writeText(traceId);
  vscode.window.showInformationMessage(`Copied: ${traceId}`);
}

async function openTraceInBrowser(node?: TraceTreeNode) {
  if (!client) {
    vscode.window.showWarningMessage('Not connected to LLMTrace collector');
    return;
  }

  let traceId: string;

  if (node && node.type === 'trace') {
    const trace = node.data as Trace;
    traceId = trace.id;
  } else if (node && node.type === 'observation') {
    const obs = node.data as Observation;
    traceId = obs.trace_id || '';
  } else {
    const input = await vscode.window.showInputBox({
      prompt: 'Enter trace ID to open'
    });
    if (!input) return;
    traceId = input;
  }

  if (!traceId) {
    vscode.window.showWarningMessage('No trace ID available');
    return;
  }

  const url = `${client.getBaseUrl()}/trace/${traceId}`;
  vscode.env.openExternal(vscode.Uri.parse(url));
}

async function debugWithAi(node?: TraceTreeNode) {
  if (!client) {
    vscode.window.showWarningMessage('Not connected to LLMTrace collector');
    return;
  }

  let traceId: string;
  let traceName: string;

  if (node && node.type === 'trace') {
    const trace = node.data as Trace;
    traceId = trace.id;
    traceName = trace.name || trace.id;
  } else if (node && node.type === 'observation') {
    const obs = node.data as Observation;
    traceId = obs.trace_id || '';
    traceName = obs.name || obs.observation_type;
  } else {
    const input = await vscode.window.showInputBox({
      prompt: 'Enter trace ID to debug'
    });
    if (!input) return;
    traceId = input;
    traceName = input;
  }

  if (!traceId) {
    vscode.window.showWarningMessage('No trace ID available');
    return;
  }

  try {
    // Fetch trace and observations
    const trace = await client.getTrace(traceId);
    const observations = await client.getObservations(traceId);

    // Generate AI context
    const context = generateAiContext(trace, observations);

    // Ask what to do
    const action = await vscode.window.showQuickPick(
      [
        { label: 'Copy to Clipboard', description: 'Copy context for use with any AI', value: 'copy' },
        { label: 'Preview Context', description: 'View the generated context', value: 'preview' }
      ],
      { placeHolder: 'What would you like to do?' }
    );

    if (!action) return;

    if (action.value === 'copy') {
      await vscode.env.clipboard.writeText(context);
      vscode.window.showInformationMessage(`AI debug context for "${traceName}" copied to clipboard`);
    } else if (action.value === 'preview') {
      // Show in new document
      const doc = await vscode.workspace.openTextDocument({
        content: context,
        language: 'markdown'
      });
      await vscode.window.showTextDocument(doc, { preview: true });
    }
  } catch (error) {
    vscode.window.showErrorMessage(`Failed to generate debug context: ${error}`);
  }
}

function generateAiContext(trace: Trace, observations: Observation[]): string {
  const sections: string[] = [];

  // Header
  sections.push('# LLMTrace Debug Context');
  sections.push('');
  sections.push(`**Trace ID:** \`${trace.id}\``);
  if (trace.name) {
    sections.push(`**Trace Name:** ${trace.name}`);
  }
  sections.push(`**Environment:** ${trace.environment || 'unknown'}`);
  sections.push('');

  // Error summary if present
  const errorObs = observations.filter(o => o.level === 'ERROR');
  if (errorObs.length > 0) {
    sections.push('## Errors Detected');
    sections.push('');
    for (const error of errorObs) {
      sections.push(`### ${error.name || 'Error'}`);
      sections.push(`- **Type:** ${error.observation_type}`);
      sections.push(`- **Time:** ${error.start_time}`);
      if (error.status_message) {
        sections.push(`- **Message:** ${error.status_message}`);
      }
      if (error.model) {
        sections.push(`- **Model:** ${error.model}`);
      }
      if (error.input) {
        sections.push('');
        sections.push('**Input:**');
        sections.push('```json');
        sections.push(JSON.stringify(error.input, null, 2));
        sections.push('```');
      }
      if (error.output) {
        sections.push('');
        sections.push('**Output:**');
        sections.push('```json');
        sections.push(JSON.stringify(error.output, null, 2));
        sections.push('```');
      }
      sections.push('');
    }
  }

  // Metadata section
  sections.push('## Trace Metadata');
  sections.push('');

  // Collect unique models
  const models = [...new Set(observations.filter(o => o.model).map(o => o.model))];
  if (models.length > 0) {
    sections.push(`**Models Used:** ${models.join(', ')}`);
  }

  // Calculate totals
  const totalLatency = observations.reduce((sum, o) => sum + (o.latency || 0), 0);
  const totalInputTokens = observations.reduce((sum, o) => sum + (o.input_usage || 0), 0);
  const totalOutputTokens = observations.reduce((sum, o) => sum + (o.output_usage || 0), 0);
  const totalCost = observations.reduce((sum, o) => sum + (o.total_cost || 0), 0);

  if (totalLatency > 0) {
    sections.push(`**Total Latency:** ${totalLatency.toFixed(0)}ms`);
  }
  if (totalInputTokens > 0 || totalOutputTokens > 0) {
    sections.push(`**Tokens:** ${totalInputTokens} input / ${totalOutputTokens} output`);
  }
  if (totalCost > 0) {
    sections.push(`**Total Cost:** $${totalCost.toFixed(4)}`);
  }
  sections.push('');

  // Observation tree
  sections.push('## Observation Timeline');
  sections.push('');
  sections.push('```');

  // Build tree structure
  const rootObs = observations.filter(o => !o.parent_observation_id);
  const childMap = new Map<string, Observation[]>();
  for (const obs of observations) {
    if (obs.parent_observation_id) {
      const children = childMap.get(obs.parent_observation_id) || [];
      children.push(obs);
      childMap.set(obs.parent_observation_id, children);
    }
  }

  function renderTree(obs: Observation, indent: number): void {
    const prefix = '  '.repeat(indent);
    const statusIcon = obs.level === 'ERROR' ? '[ERROR]' : '[OK]';
    const duration = obs.latency ? `${obs.latency.toFixed(0)}ms` : '?ms';
    const model = obs.model ? ` (${obs.model})` : '';
    sections.push(`${prefix}${statusIcon} ${obs.observation_type}: ${obs.name || 'unnamed'} - ${duration}${model}`);

    const children = childMap.get(obs.id) || [];
    for (const child of children) {
      renderTree(child, indent + 1);
    }
  }

  for (const obs of rootObs) {
    renderTree(obs, 0);
  }

  sections.push('```');
  sections.push('');

  // Request for AI
  sections.push('---');
  sections.push('');
  if (errorObs.length > 0) {
    sections.push('Please analyze these errors and help me understand:');
    sections.push('1. What caused the error(s)?');
    sections.push('2. What is the likely root cause?');
    sections.push('3. How can I fix this issue?');
    sections.push('4. Are there any patterns or best practices I should follow?');
  } else {
    sections.push('Please analyze this LLM trace and help me understand:');
    sections.push('1. Is this execution pattern optimal?');
    sections.push('2. Are there any potential issues or inefficiencies?');
    sections.push('3. What improvements would you suggest?');
    sections.push('4. Are the token counts and costs reasonable for this operation?');
  }

  return sections.join('\n');
}

export function deactivate() {
  if (client) {
    client.dispose();
  }
}
