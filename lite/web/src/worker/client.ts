import type { EngineStats, Place, RouteRequest, RouteResponse, WorkerResponse } from '../types';

type Listener = (stats: EngineStats) => void;

export class RouterClient {
  private worker: Worker;
  private nextId = 1;
  private pending = new Map<
    number,
    { resolve: (v: unknown) => void; reject: (e: Error) => void }
  >();
  private onProgress?: (message: string) => void;
  private onReady?: Listener;
  private onSearchReady?: Listener;
  private onError?: (message: string) => void;

  constructor(callbacks: {
    onProgress?: (message: string) => void;
    onReady?: Listener;
    onSearchReady?: Listener;
    onError?: (message: string) => void;
  }) {
    this.onProgress = callbacks.onProgress;
    this.onReady = callbacks.onReady;
    this.onSearchReady = callbacks.onSearchReady;
    this.onError = callbacks.onError;

    this.worker = new Worker(new URL('./router.worker.ts', import.meta.url), {
      type: 'module',
    });
    this.worker.onmessage = (e: MessageEvent<WorkerResponse>) => this.handleMessage(e.data);
    this.worker.onerror = (e) => this.onError?.(e.message || 'Worker error');

    const dataRoot = new URL('./data/', window.location.href).href;
    this.worker.postMessage({ type: 'init', dataRoot });
  }

  private handleMessage(msg: WorkerResponse): void {
    switch (msg.type) {
      case 'progress':
        this.onProgress?.(msg.message);
        break;
      case 'ready':
        this.onReady?.(msg.stats);
        break;
      case 'search-ready':
        this.onSearchReady?.(msg.stats);
        break;
      case 'search-result': {
        const p = this.pending.get(msg.id);
        if (p) {
          this.pending.delete(msg.id);
          p.resolve({ places: msg.places, durationMs: msg.durationMs });
        }
        break;
      }
      case 'route-result': {
        const p = this.pending.get(msg.id);
        if (p) {
          this.pending.delete(msg.id);
          p.resolve({
            response: msg.response,
            durationMs: msg.durationMs,
            memoryBytes: msg.memoryBytes,
          });
        }
        break;
      }
      case 'error': {
        if (msg.id !== undefined) {
          const p = this.pending.get(msg.id);
          if (p) {
            this.pending.delete(msg.id);
            p.reject(new Error(msg.message));
            break;
          }
        }
        this.onError?.(msg.message);
        break;
      }
    }
  }

  search(query: string, limit = 6): Promise<{ places: Place[]; durationMs: number }> {
    const id = this.nextId++;
    return new Promise((resolve, reject) => {
      this.pending.set(id, {
        resolve: resolve as (v: unknown) => void,
        reject,
      });
      this.worker.postMessage({ type: 'search', id, query, limit });
    });
  }

  route(
    request: RouteRequest
  ): Promise<{ response: RouteResponse; durationMs: number; memoryBytes: number }> {
    const id = this.nextId++;
    return new Promise((resolve, reject) => {
      this.pending.set(id, {
        resolve: resolve as (v: unknown) => void,
        reject,
      });
      this.worker.postMessage({ type: 'route', id, request });
    });
  }

  dispose(): void {
    this.worker.terminate();
  }
}
