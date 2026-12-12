import * as vscode from 'vscode';
import { CollectorClient } from './collector';
import { Trace, Observation, TraceTreeNode } from './types';

export class TraceExplorerProvider implements vscode.TreeDataProvider<TraceTreeNode> {
  private _onDidChangeTreeData = new vscode.EventEmitter<TraceTreeNode | undefined>();
  readonly onDidChangeTreeData = this._onDidChangeTreeData.event;

  private traces: Map<string, TraceTreeNode> = new Map();
  private observations: Map<string, TraceTreeNode> = new Map();

  constructor(private client: CollectorClient) {
    // Subscribe to live updates
    client.onTrace(({ event, trace }) => {
      this.handleTraceEvent(event, trace);
    });

    client.onObservation(({ event, observation }) => {
      this.handleObservationEvent(event, observation);
    });
  }

  private handleTraceEvent(event: string, trace: Trace): void {
    const node = this.traces.get(trace.id);

    if (event === 'created' || !node) {
      const newNode: TraceTreeNode = {
        id: trace.id,
        name: trace.name || trace.id.substring(0, 8),
        type: 'trace',
        status: 'running',
        children: [],
        data: trace,
        duration: trace.duration,
        cost: trace.total_cost
      };
      this.traces.set(trace.id, newNode);
    } else {
      // Update existing
      node.name = trace.name || trace.id.substring(0, 8);
      node.data = trace;
      node.duration = trace.duration;
      node.cost = trace.total_cost;
      if (trace.duration) {
        node.status = 'completed';
      }
    }

    this._onDidChangeTreeData.fire(undefined);
  }

  private handleObservationEvent(event: string, observation: Observation): void {
    const traceNode = this.traces.get(observation.trace_id);
    if (!traceNode) return;

    const obsNode: TraceTreeNode = {
      id: observation.id,
      name: observation.name || observation.observation_type,
      type: 'observation',
      status: observation.end_time ? 'completed' : 'running',
      children: [],
      data: observation,
      observationType: observation.observation_type,
      duration: observation.duration,
      cost: observation.total_cost
    };

    // Check for error status
    if (observation.level === 'ERROR') {
      obsNode.status = 'error';
    }

    // Handle hierarchy
    if (observation.parent_observation_id) {
      const parent = this.observations.get(observation.parent_observation_id);
      if (parent) {
        const existingIndex = parent.children.findIndex(c => c.id === observation.id);
        if (existingIndex >= 0) {
          parent.children[existingIndex] = obsNode;
        } else {
          parent.children.push(obsNode);
        }
      }
    } else {
      const existingIndex = traceNode.children.findIndex(c => c.id === observation.id);
      if (existingIndex >= 0) {
        traceNode.children[existingIndex] = obsNode;
      } else {
        traceNode.children.push(obsNode);
      }
    }

    this.observations.set(observation.id, obsNode);
    this._onDidChangeTreeData.fire(undefined);
  }

  async refresh(): Promise<void> {
    try {
      const traces = await this.client.getTraces({ limit: 50 });
      this.traces.clear();
      this.observations.clear();

      for (const trace of traces) {
        const node: TraceTreeNode = {
          id: trace.id,
          name: trace.name || trace.id.substring(0, 8),
          type: 'trace',
          status: trace.duration ? 'completed' : 'running',
          children: [],
          data: trace,
          duration: trace.duration,
          cost: trace.total_cost
        };
        this.traces.set(trace.id, node);
      }

      this._onDidChangeTreeData.fire(undefined);
    } catch (error) {
      vscode.window.showErrorMessage(`Failed to refresh traces: ${error}`);
    }
  }

  clear(): void {
    this.traces.clear();
    this.observations.clear();
    this._onDidChangeTreeData.fire(undefined);
  }

  getTreeItem(element: TraceTreeNode): vscode.TreeItem {
    const item = new vscode.TreeItem(
      element.name,
      element.children.length > 0 || element.type === 'trace'
        ? vscode.TreeItemCollapsibleState.Collapsed
        : vscode.TreeItemCollapsibleState.None
    );

    item.id = element.id;
    item.contextValue = element.type;

    // Build description
    const parts: string[] = [];
    if (element.duration) {
      parts.push(this.formatDuration(element.duration));
    }
    if (element.cost) {
      parts.push(`$${element.cost.toFixed(4)}`);
    }
    if (element.observationType && element.type === 'observation') {
      parts.unshift(element.observationType);
    }
    item.description = parts.join(' | ');

    // Set icon based on status and type
    if (element.status === 'paused') {
      item.iconPath = new vscode.ThemeIcon('debug-pause', new vscode.ThemeColor('debugIcon.pauseForeground'));
    } else if (element.status === 'running') {
      item.iconPath = new vscode.ThemeIcon('sync~spin');
    } else if (element.status === 'error') {
      item.iconPath = new vscode.ThemeIcon('error', new vscode.ThemeColor('errorForeground'));
    } else if (element.type === 'trace') {
      item.iconPath = new vscode.ThemeIcon('list-tree');
    } else {
      // Observation type icons
      const obsType = element.observationType?.toLowerCase();
      if (obsType === 'generation' || obsType === 'llm') {
        item.iconPath = new vscode.ThemeIcon('sparkle');
      } else if (obsType === 'span') {
        item.iconPath = new vscode.ThemeIcon('symbol-function');
      } else if (obsType === 'event') {
        item.iconPath = new vscode.ThemeIcon('symbol-event');
      } else {
        item.iconPath = new vscode.ThemeIcon('check');
      }
    }

    // Command to show details
    item.command = {
      command: 'llmtrace.showTraceDetails',
      title: 'Show Details',
      arguments: [element]
    };

    return item;
  }

  async getChildren(element?: TraceTreeNode): Promise<TraceTreeNode[]> {
    if (!element) {
      // Root level - return all traces sorted by time
      return Array.from(this.traces.values()).sort((a, b) => {
        const aTime = (a.data as Trace).created_at;
        const bTime = (b.data as Trace).created_at;
        return new Date(bTime).getTime() - new Date(aTime).getTime();
      });
    }

    // If it's a trace and we don't have children yet, fetch them
    if (element.type === 'trace' && element.children.length === 0) {
      try {
        const observations = await this.client.getObservations(element.id);

        // Build tree from observations
        const obsMap = new Map<string, TraceTreeNode>();
        const rootObs: TraceTreeNode[] = [];

        for (const obs of observations) {
          const node: TraceTreeNode = {
            id: obs.id,
            name: obs.name || obs.observation_type,
            type: 'observation',
            status: obs.end_time ? 'completed' : 'running',
            children: [],
            data: obs,
            observationType: obs.observation_type,
            duration: obs.duration,
            cost: obs.total_cost
          };

          if (obs.level === 'ERROR') {
            node.status = 'error';
          }

          obsMap.set(obs.id, node);
          this.observations.set(obs.id, node);
        }

        // Build hierarchy
        for (const obs of observations) {
          const node = obsMap.get(obs.id)!;
          if (obs.parent_observation_id) {
            const parent = obsMap.get(obs.parent_observation_id);
            if (parent) {
              parent.children.push(node);
            } else {
              rootObs.push(node);
            }
          } else {
            rootObs.push(node);
          }
        }

        element.children = rootObs;
      } catch (error) {
        vscode.window.showErrorMessage(`Failed to fetch observations: ${error}`);
      }
    }

    return element.children;
  }

  private formatDuration(ms: number): string {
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

  getParent(element: TraceTreeNode): TraceTreeNode | undefined {
    if (element.type === 'trace') {
      return undefined;
    }

    const obs = element.data as Observation;
    if (obs.parent_observation_id) {
      return this.observations.get(obs.parent_observation_id);
    }

    return this.traces.get(obs.trace_id);
  }
}
