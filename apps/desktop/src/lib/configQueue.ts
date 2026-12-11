export interface ConfigSaveQueueOptions<T> {
  save: (value: T) => Promise<T>;
  debounceMs?: number;
  onSaved?: (saved: T, isLatest: boolean) => void;
  onError?: (error: unknown) => void;
}

/**
 * Debounces rapid config mutations and serializes persistence calls so an older
 * in-flight save never overwrites newer optimistic UI state.
 */
export class ConfigSaveQueue<T> {
  private readonly saveFn: (value: T) => Promise<T>;
  private readonly debounceMs: number;
  private readonly onSaved?: (saved: T, isLatest: boolean) => void;
  private readonly onError?: (error: unknown) => void;

  private pending: T | null = null;
  private generation = 0;
  private timer: ReturnType<typeof setTimeout> | null = null;
  private inFlight: Promise<void> | null = null;

  constructor(options: ConfigSaveQueueOptions<T>) {
    this.saveFn = options.save;
    this.debounceMs = options.debounceMs ?? 220;
    this.onSaved = options.onSaved;
    this.onError = options.onError;
  }

  enqueue(value: T): void {
    this.pending = value;
    this.generation += 1;
    this.clearTimer();
    this.timer = setTimeout(() => {
      this.timer = null;
      void this.pump();
    }, this.debounceMs);
  }

  async flush(): Promise<void> {
    this.clearTimer();
    while (this.pending !== null || this.inFlight !== null) {
      if (this.inFlight !== null) {
        await this.inFlight;
      } else {
        await this.pump();
      }
    }
  }

  dispose(): void {
    this.clearTimer();
    this.pending = null;
  }

  private clearTimer(): void {
    if (this.timer !== null) {
      clearTimeout(this.timer);
      this.timer = null;
    }
  }

  private pump(): Promise<void> {
    if (this.inFlight !== null) {
      return this.inFlight;
    }

    const run = async () => {
      while (this.pending !== null) {
        this.clearTimer();
        const candidate = this.pending;
        const candidateGen = this.generation;
        this.pending = null;

        try {
          const saved = await this.saveFn(candidate);
          const isLatest = candidateGen === this.generation && this.pending === null;
          this.onSaved?.(saved, isLatest);
        } catch (err) {
          this.onError?.(err);
        }
      }
    };

    const promise = run().finally(() => {
      this.inFlight = null;
    });
    this.inFlight = promise;
    return promise;
  }
}
