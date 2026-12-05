import init, { WasmTween } from "./pkg/katang_wasm";

export type Easing =
  | "linear"
  | "in-quad"
  | "out-quad"
  | "in-out-quad"
  | "in-cubic"
  | "out-cubic"
  | "in-out-cubic"
  | "in-quart"
  | "out-quart"
  | "in-out-quart"
  | "out-sine"
  | "in-out-sine"
  | "in-back"
  | "out-back"
  | "in-out-back"
  | "out-expo"
  | "out-elastic"
  | "out-bounce";

export interface TweenOptions {
  from: number;
  to: number;
  durationMs: number;
  delayMs?: number;
  easing?: Easing;
}

/** A scalar tween powered by Katang's shared Rust engine. */
export class KatangTween {
  private constructor(private readonly inner: WasmTween) {}

  /** Initializes the WASM module and creates a tween. */
  static async create(options: TweenOptions): Promise<KatangTween> {
    await init();
    const inner = new WasmTween(
      options.from,
      options.to,
      options.durationMs,
      options.delayMs ?? 0,
      options.easing ?? "linear",
    );
    return new KatangTween(inner);
  }

  /** Starts or restarts playback using a host-provided monotonic timestamp. */
  play(nowMs: number): void {
    this.inner.play(nowMs);
  }

  /** Pauses playback using a host-provided monotonic timestamp. */
  pause(nowMs: number): void {
    this.inner.pause(nowMs);
  }

  /** Resumes playback using a host-provided monotonic timestamp. */
  resume(nowMs: number): void {
    this.inner.resume(nowMs);
  }

  /** Returns the sampled value, or null while no frame is available. */
  tick(nowMs: number): number | null {
    const value = this.inner.tick(nowMs);
    return Number.isNaN(value) ? null : value;
  }

  cancel(): void {
    this.inner.cancel();
  }

  reset(): void {
    this.inner.reset();
  }

  get state(): string {
    return this.inner.state();
  }
}
