// `EventTarget`, `Event`, `AbortController` and `AbortSignal`. `modules.rs`
// adds this file to programs that name one of them. A program can have a type
// `Event` of its own, so the others use `__Event`.

class __Event {
  __event_type: string;
  __event_flags: number;
  __event_time: number = performance.now();
  __event_target: any = null;
  __event_prevented: boolean = false;
  __event_stopped: boolean = false;
  constructor(type: string, init?: { cancelable?: boolean; bubbles?: boolean; composed?: boolean }) {
    this.__event_type = type;
    this.__event_flags = init === undefined ? 0 : (init.cancelable === true ? 1 : 0) | (init.bubbles === true ? 2 : 0) | (init.composed === true ? 4 : 0);
  }
  get isTrusted(): boolean { return false; }
  get type(): string { return this.__event_type; }
  get cancelable(): boolean { return (this.__event_flags & 1) !== 0; }
  get bubbles(): boolean { return (this.__event_flags & 2) !== 0; }
  get composed(): boolean { return (this.__event_flags & 4) !== 0; }
  get timeStamp(): number { return this.__event_time; }
  get defaultPrevented(): boolean { return this.__event_prevented; }
  get returnValue(): boolean { return !this.__event_prevented; }
  get target(): any { return this.__event_target; }
  get currentTarget(): any { return this.__event_target; }
  get srcElement(): any { return this.__event_target; }
  preventDefault(): void { if (this.cancelable) this.__event_prevented = true; }
  stopPropagation(): void {}
  stopImmediatePropagation(): void { this.__event_stopped = true; }
}
class Event extends __Event {}

class __Handler {
  gone: boolean = false;
  constructor(readonly type: string, readonly f: (e: any) => void, readonly once: boolean) {}
}

class EventTarget {
  __target_handlers: __Handler[] = [];
  addEventListener(type: string, f: ((e: any) => void) | null, options?: boolean | { once?: boolean; capture?: boolean; passive?: boolean; signal?: AbortSignal }): void {
    if (f === null) return;
    let once = false;
    if (options !== undefined && typeof options !== "boolean") {
      once = options.once === true;
      const signal = options.signal;
      if (signal !== undefined) {
        if (signal.aborted) return;
        signal.addEventListener("abort", () => this.removeEventListener(type, f));
      }
    }
    for (const h of this.__target_handlers) if (h.type === type && h.f === f) return;
    this.__target_handlers.push(new __Handler(type, f, once));
  }
  removeEventListener(type: string, f: ((e: any) => void) | null, options?: boolean | { capture?: boolean }): void {
    for (let i = 0; i < this.__target_handlers.length; i++) {
      const h = this.__target_handlers[i];
      if (h.type === type && h.f === f) { h.gone = true; this.__target_handlers.splice(i, 1); return; }
    }
  }
  dispatchEvent(event: __Event): boolean {
    event.__event_target = this;
    // Those that are added now are not called for this event.
    for (const h of this.__target_handlers.slice()) {
      if (h.gone || h.type !== event.type) continue;
      if (h.once) this.removeEventListener(h.type, h.f);
      const f = h.f;
      __giveThis(f, this);
      f(event);
      if (event.__event_stopped) break;
    }
    return !event.defaultPrevented;
  }
}

class AbortSignal extends EventTarget {
  aborted: boolean = false;
  __signal_reason: any = undefined;
  __signal_onabort: ((e: any) => void) | null = null;
  __signal_after: AbortSignal[] = [];
  get reason(): any { return this.__signal_reason; }
  get onabort(): ((e: any) => void) | null { return this.__signal_onabort; }
  set onabort(f: ((e: any) => void) | null) {
    this.removeEventListener("abort", this.__signal_onabort);
    this.__signal_onabort = f;
    this.addEventListener("abort", f);
  }
  throwIfAborted(): void { if (this.aborted) throw this.__signal_reason; }
  __abort(reason: any): void {
    if (this.aborted) return;
    this.aborted = true;
    this.__signal_reason = reason === undefined ? new DOMException("This operation was aborted", "AbortError") : reason;
    // All of them are aborted before any handler runs.
    const after: AbortSignal[] = [];
    for (const s of this.__signal_after) if (!s.aborted) { s.aborted = true; s.__signal_reason = this.__signal_reason; after.push(s); }
    this.dispatchEvent(new __Event("abort"));
    for (const s of after) s.dispatchEvent(new __Event("abort"));
  }
  static abort(reason?: any): AbortSignal {
    const s = new AbortSignal();
    s.__abort(reason);
    return s;
  }
  static timeout(ms: number): AbortSignal {
    const s = new AbortSignal();
    setTimeout(() => s.__abort(new DOMException("The operation was aborted due to timeout", "TimeoutError")), ms).unref();
    return s;
  }
  static any(signals: Iterable<AbortSignal>): AbortSignal {
    const s = new AbortSignal(), all = [...signals];
    for (const of of all) if (of.aborted) { s.__abort(of.__signal_reason); return s; }
    for (const of of all) of.__signal_after.push(s);
    return s;
  }
}

class AbortController {
  readonly signal: AbortSignal = new AbortSignal();
  abort(reason?: any): void { this.signal.__abort(reason); }
}
