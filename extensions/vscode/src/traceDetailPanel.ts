import * as vscode from 'vscode';
import { Trace, Observation } from './types';
import { CollectorClient } from './collector';

/**
 * Enhanced trace detail panel with interactive visualization
 */
export class TraceDetailPanel {
  public static currentPanel: TraceDetailPanel | undefined;
  private readonly panel: vscode.WebviewPanel;
  private readonly extensionUri: vscode.Uri;
  private client: CollectorClient | undefined;
  private trace: Trace | undefined;
  private observations: Observation[] = [];
  private disposables: vscode.Disposable[] = [];

  public static createOrShow(
    extensionUri: vscode.Uri,
    client: CollectorClient | undefined,
    trace: Trace
  ) {
    const column = vscode.window.activeTextEditor
      ? vscode.window.activeTextEditor.viewColumn
      : undefined;

    // If we already have a panel, show it
    if (TraceDetailPanel.currentPanel) {
      TraceDetailPanel.currentPanel.panel.reveal(column);
      TraceDetailPanel.currentPanel.update(trace, client);
      return;
    }

    // Create a new panel
    const panel = vscode.window.createWebviewPanel(
      'llmtraceDetail',
      `Trace: ${trace.name || trace.id.substring(0, 8)}`,
      column || vscode.ViewColumn.One,
      {
        enableScripts: true,
        retainContextWhenHidden: true,
        localResourceRoots: [extensionUri]
      }
    );

    TraceDetailPanel.currentPanel = new TraceDetailPanel(panel, extensionUri, client, trace);
  }

  private constructor(
    panel: vscode.WebviewPanel,
    extensionUri: vscode.Uri,
    client: CollectorClient | undefined,
    trace: Trace
  ) {
    this.panel = panel;
    this.extensionUri = extensionUri;
    this.client = client;
    this.trace = trace;

    // Set the webview's initial html content
    this.loadTraceData();

    // Listen for when the panel is disposed
    this.panel.onDidDispose(() => this.dispose(), null, this.disposables);

    // Handle messages from the webview
    this.panel.webview.onDidReceiveMessage(
      async (message) => {
        switch (message.command) {
          case 'refresh':
            await this.loadTraceData();
            break;
          case 'copyId':
            await vscode.env.clipboard.writeText(message.id);
            vscode.window.showInformationMessage('ID copied to clipboard');
            break;
          case 'openInBrowser':
            if (this.trace) {
              const config = vscode.workspace.getConfiguration('llmtrace');
              const collectorUrl = config.get<string>('collectorUrl') || 'http://localhost:8080';
              const url = `${collectorUrl}/traces/${this.trace.id}`;
              vscode.env.openExternal(vscode.Uri.parse(url));
            }
            break;
        }
      },
      null,
      this.disposables
    );
  }

  public async update(trace: Trace, client: CollectorClient | undefined) {
    this.trace = trace;
    this.client = client;
    this.panel.title = `Trace: ${trace.name || trace.id.substring(0, 8)}`;
    await this.loadTraceData();
  }

  private async loadTraceData() {
    if (!this.trace || !this.client) {
      this.panel.webview.html = this.getLoadingHtml();
      return;
    }

    try {
      this.observations = await this.client.getObservations(this.trace.id);
      this.panel.webview.html = this.getHtmlForWebview();
    } catch (error) {
      this.panel.webview.html = this.getErrorHtml(String(error));
    }
  }

  private getLoadingHtml(): string {
    return `<!DOCTYPE html>
<html>
<head>
  <style>
    body {
      display: flex;
      justify-content: center;
      align-items: center;
      height: 100vh;
      margin: 0;
      background: var(--vscode-editor-background);
      color: var(--vscode-foreground);
    }
    .loader {
      border: 4px solid var(--vscode-panel-border);
      border-top: 4px solid var(--vscode-button-background);
      border-radius: 50%;
      width: 40px;
      height: 40px;
      animation: spin 1s linear infinite;
    }
    @keyframes spin {
      0% { transform: rotate(0deg); }
      100% { transform: rotate(360deg); }
    }
  </style>
</head>
<body>
  <div class="loader"></div>
</body>
</html>`;
  }

  private getErrorHtml(error: string): string {
    return `<!DOCTYPE html>
<html>
<head>
  <style>
    body {
      display: flex;
      flex-direction: column;
      justify-content: center;
      align-items: center;
      height: 100vh;
      margin: 0;
      background: var(--vscode-editor-background);
      color: var(--vscode-foreground);
    }
    .error-icon { font-size: 48px; margin-bottom: 16px; }
    .error-message { color: var(--vscode-errorForeground); }
  </style>
</head>
<body>
  <div class="error-icon">⚠️</div>
  <p class="error-message">${error}</p>
</body>
</html>`;
  }

  private getHtmlForWebview(): string {
    if (!this.trace) return this.getLoadingHtml();

    const trace = this.trace;
    const observations = this.observations;

    // Calculate metrics
    const totalCost = observations.reduce((sum, o) => sum + (o.total_cost || 0), 0);
    const totalTokens = observations.reduce((sum, o) => sum + (o.total_usage || 0), 0);
    const generations = observations.filter(o => o.observation_type === 'GENERATION');
    const errors = observations.filter(o => o.level === 'ERROR');

    // Build observations HTML
    const observationsHtml = this.buildObservationsHtml(observations);

    // Build timing waterfall
    const waterfallHtml = this.buildWaterfallHtml(observations);

    return `<!DOCTYPE html>
<html>
<head>
  <style>
    :root {
      --bg-primary: var(--vscode-editor-background);
      --bg-secondary: var(--vscode-sideBar-background);
      --border-color: var(--vscode-panel-border);
      --text-primary: var(--vscode-foreground);
      --text-secondary: var(--vscode-descriptionForeground);
      --accent: var(--vscode-button-background);
      --error: var(--vscode-errorForeground);
      --warning: var(--vscode-editorWarning-foreground);
      --success: #4caf50;
    }

    body {
      font-family: var(--vscode-font-family);
      margin: 0;
      padding: 0;
      background: var(--bg-primary);
      color: var(--text-primary);
    }

    .container {
      max-width: 1200px;
      margin: 0 auto;
      padding: 20px;
    }

    /* Header */
    .header {
      display: flex;
      justify-content: space-between;
      align-items: flex-start;
      margin-bottom: 24px;
      padding-bottom: 16px;
      border-bottom: 1px solid var(--border-color);
    }

    .header-info h1 {
      margin: 0 0 8px 0;
      font-size: 1.5em;
      font-weight: 600;
    }

    .trace-id {
      font-family: monospace;
      font-size: 0.85em;
      color: var(--text-secondary);
      cursor: pointer;
    }

    .trace-id:hover {
      color: var(--accent);
    }

    .header-actions {
      display: flex;
      gap: 8px;
    }

    .btn {
      padding: 6px 12px;
      border: 1px solid var(--border-color);
      border-radius: 4px;
      background: var(--bg-secondary);
      color: var(--text-primary);
      cursor: pointer;
      font-size: 0.85em;
    }

    .btn:hover {
      background: var(--accent);
      border-color: var(--accent);
    }

    .btn-primary {
      background: var(--accent);
      border-color: var(--accent);
    }

    /* Metrics Grid */
    .metrics-grid {
      display: grid;
      grid-template-columns: repeat(auto-fit, minmax(150px, 1fr));
      gap: 16px;
      margin-bottom: 24px;
    }

    .metric-card {
      background: var(--bg-secondary);
      border: 1px solid var(--border-color);
      border-radius: 8px;
      padding: 16px;
    }

    .metric-label {
      font-size: 0.75em;
      color: var(--text-secondary);
      text-transform: uppercase;
      letter-spacing: 0.05em;
      margin-bottom: 4px;
    }

    .metric-value {
      font-size: 1.5em;
      font-weight: 600;
    }

    .metric-value.error {
      color: var(--error);
    }

    /* Tabs */
    .tabs {
      display: flex;
      border-bottom: 1px solid var(--border-color);
      margin-bottom: 16px;
    }

    .tab {
      padding: 8px 16px;
      border: none;
      background: none;
      color: var(--text-secondary);
      cursor: pointer;
      font-size: 0.9em;
      border-bottom: 2px solid transparent;
      margin-bottom: -1px;
    }

    .tab:hover {
      color: var(--text-primary);
    }

    .tab.active {
      color: var(--accent);
      border-bottom-color: var(--accent);
    }

    .tab-content {
      display: none;
    }

    .tab-content.active {
      display: block;
    }

    /* Waterfall */
    .waterfall-container {
      background: var(--bg-secondary);
      border: 1px solid var(--border-color);
      border-radius: 8px;
      padding: 16px;
      overflow-x: auto;
    }

    .waterfall-row {
      display: flex;
      align-items: center;
      padding: 8px 0;
      border-bottom: 1px solid var(--border-color);
    }

    .waterfall-row:last-child {
      border-bottom: none;
    }

    .waterfall-name {
      width: 200px;
      flex-shrink: 0;
      font-size: 0.85em;
      overflow: hidden;
      text-overflow: ellipsis;
      white-space: nowrap;
    }

    .waterfall-bar-container {
      flex: 1;
      height: 20px;
      position: relative;
      margin-left: 16px;
    }

    .waterfall-bar {
      height: 100%;
      border-radius: 3px;
      position: absolute;
    }

    .waterfall-bar.generation { background: #8b5cf6; }
    .waterfall-bar.span { background: #3b82f6; }
    .waterfall-bar.tool { background: #f59e0b; }
    .waterfall-bar.agent { background: #10b981; }
    .waterfall-bar.error { background: var(--error); }

    .waterfall-duration {
      width: 80px;
      text-align: right;
      font-size: 0.85em;
      color: var(--text-secondary);
      flex-shrink: 0;
    }

    /* Observations */
    .observations-list {
      background: var(--bg-secondary);
      border: 1px solid var(--border-color);
      border-radius: 8px;
    }

    .observation-item {
      padding: 12px 16px;
      border-bottom: 1px solid var(--border-color);
      cursor: pointer;
    }

    .observation-item:last-child {
      border-bottom: none;
    }

    .observation-item:hover {
      background: var(--bg-primary);
    }

    .observation-header {
      display: flex;
      align-items: center;
      gap: 8px;
    }

    .observation-type {
      padding: 2px 8px;
      border-radius: 4px;
      font-size: 0.75em;
      font-weight: 500;
      text-transform: uppercase;
    }

    .observation-type.generation { background: #8b5cf620; color: #8b5cf6; }
    .observation-type.span { background: #3b82f620; color: #3b82f6; }
    .observation-type.tool { background: #f59e0b20; color: #f59e0b; }
    .observation-type.agent { background: #10b98120; color: #10b981; }

    .observation-name {
      font-weight: 500;
    }

    .observation-model {
      font-size: 0.85em;
      color: var(--text-secondary);
    }

    .observation-metrics {
      display: flex;
      gap: 16px;
      margin-top: 8px;
      font-size: 0.85em;
      color: var(--text-secondary);
    }

    .observation-details {
      display: none;
      margin-top: 12px;
      padding-top: 12px;
      border-top: 1px solid var(--border-color);
    }

    .observation-item.expanded .observation-details {
      display: block;
    }

    .detail-section {
      margin-bottom: 12px;
    }

    .detail-label {
      font-size: 0.75em;
      color: var(--text-secondary);
      text-transform: uppercase;
      margin-bottom: 4px;
    }

    .detail-content {
      background: var(--bg-primary);
      border: 1px solid var(--border-color);
      border-radius: 4px;
      padding: 8px;
      font-family: monospace;
      font-size: 0.85em;
      overflow-x: auto;
      max-height: 200px;
      overflow-y: auto;
      white-space: pre-wrap;
    }

    /* Environment badge */
    .env-badge {
      padding: 2px 8px;
      border-radius: 4px;
      font-size: 0.75em;
      background: var(--bg-secondary);
      border: 1px solid var(--border-color);
    }

    .env-badge.production { border-color: var(--error); color: var(--error); }
    .env-badge.staging { border-color: var(--warning); color: var(--warning); }
    .env-badge.development { border-color: var(--success); color: var(--success); }
  </style>
</head>
<body>
  <div class="container">
    <!-- Header -->
    <div class="header">
      <div class="header-info">
        <h1>${trace.name || 'Unnamed Trace'}</h1>
        <div class="trace-id" onclick="copyId('${trace.id}')" title="Click to copy">
          ID: ${trace.id}
        </div>
        <div style="margin-top: 8px;">
          ${trace.environment ? `<span class="env-badge ${trace.environment.toLowerCase()}">${trace.environment}</span>` : ''}
          ${trace.tags?.map(t => `<span class="env-badge">${t}</span>`).join(' ') || ''}
        </div>
      </div>
      <div class="header-actions">
        <button class="btn" onclick="refresh()">Refresh</button>
        <button class="btn" onclick="openInBrowser()">Open in Browser</button>
      </div>
    </div>

    <!-- Metrics -->
    <div class="metrics-grid">
      <div class="metric-card">
        <div class="metric-label">Duration</div>
        <div class="metric-value">${this.formatDuration(trace.duration)}</div>
      </div>
      <div class="metric-card">
        <div class="metric-label">Total Cost</div>
        <div class="metric-value">${totalCost > 0 ? '$' + totalCost.toFixed(4) : '-'}</div>
      </div>
      <div class="metric-card">
        <div class="metric-label">Total Tokens</div>
        <div class="metric-value">${totalTokens > 0 ? totalTokens.toLocaleString() : '-'}</div>
      </div>
      <div class="metric-card">
        <div class="metric-label">Observations</div>
        <div class="metric-value">${observations.length}</div>
      </div>
      <div class="metric-card">
        <div class="metric-label">Generations</div>
        <div class="metric-value">${generations.length}</div>
      </div>
      <div class="metric-card">
        <div class="metric-label">Errors</div>
        <div class="metric-value ${errors.length > 0 ? 'error' : ''}">${errors.length}</div>
      </div>
    </div>

    <!-- Tabs -->
    <div class="tabs">
      <button class="tab active" onclick="showTab('waterfall')">Timeline</button>
      <button class="tab" onclick="showTab('observations')">Observations</button>
      <button class="tab" onclick="showTab('raw')">Raw JSON</button>
    </div>

    <!-- Tab Content -->
    <div id="tab-waterfall" class="tab-content active">
      ${waterfallHtml}
    </div>

    <div id="tab-observations" class="tab-content">
      ${observationsHtml}
    </div>

    <div id="tab-raw" class="tab-content">
      <div class="detail-content">${JSON.stringify({ trace, observations }, null, 2)}</div>
    </div>
  </div>

  <script>
    const vscode = acquireVsCodeApi();

    function showTab(tabId) {
      document.querySelectorAll('.tab').forEach(t => t.classList.remove('active'));
      document.querySelectorAll('.tab-content').forEach(c => c.classList.remove('active'));
      event.target.classList.add('active');
      document.getElementById('tab-' + tabId).classList.add('active');
    }

    function toggleObservation(id) {
      const item = document.getElementById('obs-' + id);
      if (item) {
        item.classList.toggle('expanded');
      }
    }

    function copyId(id) {
      vscode.postMessage({ command: 'copyId', id });
    }

    function refresh() {
      vscode.postMessage({ command: 'refresh' });
    }

    function openInBrowser() {
      vscode.postMessage({ command: 'openInBrowser' });
    }
  </script>
</body>
</html>`;
  }

  private buildWaterfallHtml(observations: Observation[]): string {
    if (observations.length === 0) {
      return '<p style="text-align: center; color: var(--text-secondary);">No observations</p>';
    }

    // Sort by start time
    const sorted = [...observations].sort((a, b) =>
      new Date(a.start_time).getTime() - new Date(b.start_time).getTime()
    );

    // Calculate time range
    const startTimes = sorted.map(o => new Date(o.start_time).getTime());
    const endTimes = sorted.map(o => o.end_time ? new Date(o.end_time).getTime() : new Date(o.start_time).getTime());
    const minTime = Math.min(...startTimes);
    const maxTime = Math.max(...endTimes);
    const totalDuration = maxTime - minTime || 1;

    const rows = sorted.map(obs => {
      const startOffset = ((new Date(obs.start_time).getTime() - minTime) / totalDuration) * 100;
      const obsEnd = obs.end_time ? new Date(obs.end_time).getTime() : new Date(obs.start_time).getTime();
      const width = ((obsEnd - new Date(obs.start_time).getTime()) / totalDuration) * 100 || 1;
      const type = (obs.observation_type || 'span').toLowerCase();
      const hasError = obs.level === 'ERROR';

      return `
        <div class="waterfall-row">
          <div class="waterfall-name" title="${obs.name || obs.id}">${obs.name || obs.id.substring(0, 8)}</div>
          <div class="waterfall-bar-container">
            <div class="waterfall-bar ${hasError ? 'error' : type}" style="left: ${startOffset}%; width: ${width}%;"></div>
          </div>
          <div class="waterfall-duration">${obs.duration ? this.formatDuration(obs.duration) : '...'}</div>
        </div>
      `;
    }).join('');

    return `<div class="waterfall-container">${rows}</div>`;
  }

  private buildObservationsHtml(observations: Observation[]): string {
    if (observations.length === 0) {
      return '<p style="text-align: center; color: var(--text-secondary);">No observations</p>';
    }

    // Sort by start time
    const sorted = [...observations].sort((a, b) =>
      new Date(a.start_time).getTime() - new Date(b.start_time).getTime()
    );

    const items = sorted.map(obs => {
      const type = (obs.observation_type || 'span').toLowerCase();
      return `
        <div id="obs-${obs.id}" class="observation-item" onclick="toggleObservation('${obs.id}')">
          <div class="observation-header">
            <span class="observation-type ${type}">${obs.observation_type}</span>
            <span class="observation-name">${obs.name || obs.id.substring(0, 8)}</span>
            ${obs.model ? `<span class="observation-model">[${obs.model}]</span>` : ''}
          </div>
          <div class="observation-metrics">
            <span>${obs.duration ? this.formatDuration(obs.duration) : '...'}</span>
            ${obs.total_cost ? `<span>$${obs.total_cost.toFixed(6)}</span>` : ''}
            ${obs.total_usage ? `<span>${obs.total_usage} tokens</span>` : ''}
          </div>
          <div class="observation-details">
            ${obs.input ? `
              <div class="detail-section">
                <div class="detail-label">Input</div>
                <div class="detail-content">${this.escapeHtml(JSON.stringify(obs.input, null, 2))}</div>
              </div>
            ` : ''}
            ${obs.output ? `
              <div class="detail-section">
                <div class="detail-label">Output</div>
                <div class="detail-content">${this.escapeHtml(JSON.stringify(obs.output, null, 2))}</div>
              </div>
            ` : ''}
            ${obs.status_message ? `
              <div class="detail-section">
                <div class="detail-label">Status</div>
                <div class="detail-content">${this.escapeHtml(obs.status_message)}</div>
              </div>
            ` : ''}
          </div>
        </div>
      `;
    }).join('');

    return `<div class="observations-list">${items}</div>`;
  }

  private formatDuration(ms: number | undefined): string {
    if (!ms) return '-';
    if (ms < 1000) return `${ms.toFixed(0)}ms`;
    if (ms < 60000) return `${(ms / 1000).toFixed(2)}s`;
    return `${(ms / 60000).toFixed(1)}m`;
  }

  private escapeHtml(str: string): string {
    return str
      .replace(/&/g, '&amp;')
      .replace(/</g, '&lt;')
      .replace(/>/g, '&gt;')
      .replace(/"/g, '&quot;')
      .replace(/'/g, '&#039;');
  }

  public dispose() {
    TraceDetailPanel.currentPanel = undefined;
    this.panel.dispose();
    while (this.disposables.length) {
      const x = this.disposables.pop();
      if (x) x.dispose();
    }
  }
}

/**
 * Register trace detail commands
 */
export function registerTraceDetailCommands(
  context: vscode.ExtensionContext,
  client: () => CollectorClient | undefined
) {
  context.subscriptions.push(
    vscode.commands.registerCommand('llmtrace.openTraceDetail', async (trace: Trace) => {
      TraceDetailPanel.createOrShow(context.extensionUri, client(), trace);
    })
  );
}
