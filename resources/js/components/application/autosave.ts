import { type FilledFields, rowKey, rowOfKey } from './answers';

/**
 * The answers of a form, saved as they are given, a field at a time. Writes go to the server one after the other, in
 * the order they were made, so a row is added before anything is written in it. A write is plain data that says what
 * the form it was made from showed, and the server takes it again just the same: whatever keeps them could send them
 * once more, as one kept across a lost connection would.
 */

export type Write =
  | { kind: 'answer'; key: string; value: unknown }
  | { kind: 'add_row'; repetition: string; lid: string; position: string }
  | { kind: 'change_row'; repetition: string; row: string; position?: string; deleted?: boolean }
  /** Takes back what was changed of an answer, or of a row and what it holds, in a correction. */
  | { kind: 'revert_answer'; key: string }
  | { kind: 'revert_row'; repetition: string; row: string };

/** A write, with the sequence of the application the form it was made from was read at. */
export interface Queued {
  write: Write;
  sequence: number;
}

export interface Request {
  method: 'post' | 'put' | 'delete';
  url: string;
  data: Record<string, unknown>;
}

/** What became of a write. */
export type Outcome =
  /**
   * With when it was, on the clock of the server, which tells the answers read before it, for a choice that fills
   * in other fields, what they are by then, and for a row, the id the server knows it by.
   */
  | { status: 'saved'; at?: number; filled?: FilledFields; id?: string }
  /** The server won't take it, as when it isn't what the field takes: sending it again won't change that. */
  | { status: 'refused'; error: string }
  /** The form no longer has what it was to, since a publication: the page has to be loaded again to show the form as it is. */
  | { status: 'gone' }
  /**
   * The form can't be written to any longer. It is out of date when the page has to be loaded again to know what
   * became of it, as once it was submitted meanwhile, from another tab or by another owner.
   */
  | { status: 'stopped'; error: string; isOutdated?: boolean }
  /** The session ended: it is sent again once the form is shown to someone signed in. */
  | { status: 'paused' }
  /** It didn't reach the server, or the server couldn't take it then: it is sent again later. */
  | { status: 'unreachable' };

export type SaveState = 'saved' | 'saving' | 'retrying' | 'paused' | 'stopped';

export interface Snapshot {
  state: SaveState;
  /**
   * Why the server refused the last answer sent to a field, by the field's key, a row added, by its repetition, or the
   * last change of a row, by its `rowKey`.
   */
  refused: Record<string, string>;
  /** Why the form can't be written to, once it can't. */
  stopped: string | null;
  /** Whether the page has to be loaded again to know what became of the form, which stopped, or which was changed. */
  isOutdated: boolean;
}

interface Entry {
  /** What the write is to: later writes to it take its place while it waits. */
  target: string;
  queued: Queued;
  /** Whether it can be sent: one that is still being typed waits for the typing to stop. */
  isReady: boolean;
  timer?: ReturnType<typeof setTimeout>;
}

export interface AutosaveOptions {
  send: (request: Request) => Promise<Outcome>;
  /** The address the answers are saved under. */
  path: string;
  onChange?: (snapshot: Snapshot) => void;
  /** Told of a write the server refused, or had nowhere to put, before anything else is sent. */
  onRefused?: (write: Write) => void;
  /** Told of what the server filled in other fields with, once it saved the write, before anything else is sent. */
  onFilled?: (write: Write, filled: FilledFields) => void;
  /** Told of the id the server knows a row by, once it saved the one that was added under the lid. */
  onAdded?: (lid: string, id: string) => void;
  /** How long typing has to stop for before what was typed is sent. */
  pause?: number;
  /** How long to wait before sending again what didn't reach the server, after one failure, two… */
  retries?: number[];
}

const RETRIES = [1000, 2000, 5000, 10_000, 30_000];

export class Autosave {
  private queue: Entry[] = [];
  private sending: Entry | null = null;
  private failures = 0;
  private retry: ReturnType<typeof setTimeout> | null = null;
  private refused: Record<string, string> = {};
  private stopped: string | null = null;
  private isOutdated = false;
  private isPaused = false;
  private isDiscarded = false;
  private savedAt = 0;
  private told: Snapshot | null = null;
  private readonly options: Required<Omit<AutosaveOptions, 'onChange' | 'onRefused' | 'onFilled' | 'onAdded'>> &
    Pick<AutosaveOptions, 'onChange' | 'onRefused' | 'onFilled' | 'onAdded'>;

  constructor(options: AutosaveOptions) {
    this.options = { pause: 500, retries: RETRIES, ...options };
  }

  /** Saves the write: at once, or with `isTyped` once the typing stops or `flush` is called. */
  write(write: Write, sequence: number, { isTyped = false } = {}): void {
    const target = targetOf(write);
    const waiting = this.queue.find((entry) => entry.target === target);
    const queued = { write, sequence };

    if (waiting) {
      clearTimeout(waiting.timer);
      waiting.queued = merged(waiting.queued, queued);
      waiting.isReady = !isTyped;
    }

    const entry = waiting ?? { target, queued, isReady: !isTyped };
    if (!waiting) this.queue.push(entry);
    if (isTyped) {
      entry.timer = setTimeout(() => {
        entry.isReady = true;
        void this.pump();
      }, this.options.pause);
    }

    void this.pump();
  }

  /** Sends what is still being typed without waiting any longer, as when the field is left. */
  flush(): void {
    for (const entry of this.queue) {
      clearTimeout(entry.timer);
      entry.isReady = true;
    }

    this.resume();
  }

  /** Tries again at once what didn't reach the server, as when the connection is back. */
  resume(): void {
    if (this.retry !== null) {
      clearTimeout(this.retry);
      this.retry = null;
    }

    void this.pump();
  }

  /**
   * Sends again what was stopped or paused, as once the server shows the form again to someone who can write to it:
   * whatever kept the writes from it no longer holds.
   */
  reopen(): void {
    this.stopped = null;
    this.isOutdated = false;
    this.isPaused = false;
    this.resume();
  }

  /** Takes back the writes that are yet to be sent and are no longer to be, as those to a row the server refused. */
  drop(isDropped: (write: Write) => boolean): void {
    for (const entry of this.queue.filter(({ queued }) => isDropped(queued.write))) clearTimeout(entry.timer);
    this.queue = this.queue.filter(({ queued }) => !isDropped(queued.write));
    this.changed();
  }

  /** Sends nothing more, as once the user it writes for is signed out: what is on its way still lands. */
  discard(): void {
    for (const entry of this.queue) clearTimeout(entry.timer);
    if (this.retry !== null) clearTimeout(this.retry);
    this.queue = [];
    this.retry = null;
    this.isDiscarded = true;
  }

  /**
   * Forgets why the server refused what the form no longer shows, for all but the keys. Each is told from then on by
   * the key it is given with, which is another once the form knows the row of an answer by its id.
   */
  keepRefused(keys: ReadonlyMap<string, string>): void {
    const kept = Object.entries(this.refused).flatMap(([key, error]) => {
      const renamed = keys.get(key);

      return renamed === undefined ? [] : [[renamed, error]];
    });
    if (kept.length === Object.keys(this.refused).length && kept.every(([key]) => key in this.refused)) return;

    this.refused = Object.fromEntries(kept);
    this.changed();
  }

  /** Forgets why the server refused the last answer to the field, once another took its place. */
  forgetRefused(key: string): void {
    if (!(key in this.refused)) return;

    const { [key]: _, ...others } = this.refused;
    this.refused = others;
    this.changed();
  }

  /** Whether some such write is yet to be sent. */
  isWaiting(isIt: (write: Write) => boolean): boolean {
    return this.queue.some(({ queued }) => isIt(queued.write));
  }

  /** When the last write was saved, on the clock of the server: 0 before any was. */
  lastSavedAt(): number {
    return this.savedAt;
  }

  /** Whether some of the answers are yet to be saved. */
  hasPending(): boolean {
    return this.sending !== null || this.queue.length > 0;
  }

  snapshot(): Snapshot {
    const state: SaveState = this.stopped
      ? 'stopped'
      : this.isPaused
        ? 'paused'
        : // Also while it is sent again: it would otherwise be announced anew each time that fails.
          this.retry !== null || (this.failures > 0 && this.hasPending())
          ? 'retrying'
          : this.hasPending()
            ? 'saving'
            : 'saved';

    return { state, refused: this.refused, stopped: this.stopped, isOutdated: this.isOutdated };
  }

  private async pump(): Promise<void> {
    this.changed();
    if (this.isDiscarded || this.sending || this.stopped || this.isPaused || this.retry !== null) return;

    const index = this.queue.findIndex((entry) => entry.isReady);
    if (index === -1) return;

    const [entry] = this.queue.splice(index, 1);
    this.sending = entry;
    const outcome = await this.options.send(requestFor(this.options.path, entry.queued));
    this.sending = null;

    switch (outcome.status) {
      case 'saved':
        this.failures = 0;
        this.savedAt = outcome.at ?? this.savedAt;
        this.forget(entry);
        if (outcome.filled) this.options.onFilled?.(entry.queued.write, outcome.filled);
        if (outcome.id && entry.queued.write.kind === 'add_row') {
          this.options.onAdded?.(entry.queued.write.lid, outcome.id);
        }
        break;
      case 'gone':
        this.failures = 0;
        this.isOutdated = true;
        this.forget(entry);
        this.options.onRefused?.(entry.queued.write);
        break;
      case 'refused':
        this.failures = 0;
        this.refused = { ...this.refused, [refusalKeyOf(entry.queued.write)]: outcome.error };
        this.options.onRefused?.(entry.queued.write);
        break;
      case 'stopped':
        this.stopped = outcome.error;
        this.isOutdated = outcome.isOutdated ?? false;
        this.queue.unshift(entry);
        break;
      case 'paused':
        this.isPaused = true;
        this.putBack(entry);
        break;
      case 'unreachable':
        this.putBack(entry);
        this.wait();
        break;
    }

    void this.pump();
  }

  /** Takes back the refusal of an earlier answer to the field, or row added to the repetition, once one is saved. */
  private forget({ queued: { write } }: Entry): void {
    const refusal = refusalKeyOf(write);
    const isForgotten = (key: string) =>
      key === refusal || (write.kind === 'revert_row' && rowOfKey(key) === write.row);
    if (!Object.keys(this.refused).some(isForgotten)) return;

    this.refused = Object.fromEntries(Object.entries(this.refused).filter(([key]) => !isForgotten(key)));
  }

  /** Puts a write that didn't go through back ahead of the others, unless a later one to the same target took its place. */
  private putBack(entry: Entry): void {
    const later = this.queue.find((waiting) => waiting.target === entry.target);

    if (later) {
      later.queued = merged(entry.queued, later.queued);
    } else {
      this.queue.unshift(entry);
    }
  }

  private wait(): void {
    const { retries } = this.options;
    const delay = retries[Math.min(this.failures, retries.length - 1)];
    this.failures += 1;
    this.retry = setTimeout(() => {
      this.retry = null;
      void this.pump();
    }, delay);
  }

  /** Tells how the saving stands, unless it stands as it was last told: the form would render again for nothing. */
  private changed(): void {
    const { told } = this;
    const next = this.snapshot();
    const isTold =
      told?.state === next.state &&
      told.refused === next.refused &&
      told.stopped === next.stopped &&
      told.isOutdated === next.isOutdated;
    if (isTold) return;

    this.told = next;
    this.options.onChange?.(next);
  }
}

/** What a write is to: the answer to a field, a row added, or a row changed. */
function targetOf(write: Write): string {
  switch (write.kind) {
    case 'answer':
    case 'revert_answer':
      return `answer ${write.key}`;
    case 'add_row':
      return `add ${write.lid}`;
    case 'change_row':
      return `change ${write.row}`;
    case 'revert_row':
      return `revert ${write.row}`;
  }
}

/** What the refusal of a write is told by: the field of an answer, the repetition of a row added, or a row changed. */
function refusalKeyOf(write: Write): string {
  switch (write.kind) {
    case 'answer':
    case 'revert_answer':
      return write.key;
    case 'add_row':
      return write.repetition;
    case 'change_row':
    case 'revert_row':
      return rowKey(write.repetition, write.row);
  }
}

/** A later write to the same target, in place of an earlier one: what a row changes adds up. */
function merged(earlier: Queued, later: Queued): Queued {
  if (earlier.write.kind === 'change_row' && later.write.kind === 'change_row') {
    const { position, deleted } = later.write;

    return {
      ...later,
      write: {
        ...earlier.write,
        ...(position !== undefined && { position }),
        ...(deleted !== undefined && { deleted }),
      },
    };
  }

  return later;
}

/** The request that makes the write, under the address the answers are saved under. */
export function requestFor(path: string, { write, sequence }: Queued): Request {
  switch (write.kind) {
    case 'answer':
      return { method: 'put', url: `${path}/answers/${write.key}`, data: { sequence, value: write.value } };
    case 'add_row': {
      const { repetition, lid, position } = write;

      return { method: 'post', url: `${path}/rows`, data: { repetition, lid, position, sequence } };
    }
    case 'change_row': {
      const { row, kind: _, repetition: _repetition, ...change } = write;

      return { method: 'put', url: `${path}/rows/${row}`, data: { ...change, sequence } };
    }
    case 'revert_answer':
      return { method: 'delete', url: `${path}/answers/${write.key}`, data: {} };
    case 'revert_row':
      return { method: 'delete', url: `${path}/rows/${write.row}`, data: {} };
  }
}
