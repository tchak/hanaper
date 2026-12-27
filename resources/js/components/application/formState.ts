import type { SchemaNode } from '../schema/types';
import {
  type Answers,
  answerKey,
  answersOf,
  type FilledFields,
  fieldOfKey,
  type Row,
  rowOfKey,
  type SentAnswers,
  type Shown,
  sentValue,
  withAnswer,
  withFilled,
} from './answers';
import { Autosave, type Outcome, type Request, type Snapshot, type Write } from './autosave';
import { type Conflict, isAboutRow, type SentCorrection } from './changes';
import { addedRow, inOrder, moved } from './rows';

export interface FormView {
  answers: Answers;
  saving: Snapshot;
  /** For the form of a correction: what it changes, and what is left to settle before it is sent. */
  correction: { main: Answers; conflicts: Conflict[] } | null;
}

/**
 * The answers of an application as its form shows them, with the writes that save them. It is kept for as long as
 * the tab is open, apart from the page that shows it: going back to a page that was left, or through the pages of
 * the form with the browser's history, finds the answers as they were left, and not as the server last sent them,
 * which may not have every write yet.
 */
export class FormState {
  private view: FormView;
  private sequence: number;
  /** When the answers that were last taken from the server were read. */
  private readAt: number;
  private readonly autosave: Autosave;
  private edits = 0;
  /** The ids the server knows the rows that were added here by, by their lids: it sends them by these. */
  private readonly ids = new Map<string, string>();
  private readonly listeners = new Set<() => void>();

  constructor(
    path: string,
    sent: SentAnswers,
    send: (request: Request) => Promise<Outcome>,
    correction: SentCorrection | null = null,
  ) {
    this.sequence = sent.sequence;
    this.readAt = sent.read_at;
    this.view = {
      answers: answersOf(sent),
      saving: { state: 'saved', refused: {}, stopped: null, isOutdated: false },
      correction: correctionOf(correction),
    };
    this.autosave = new Autosave({
      send,
      path,
      onChange: (saving) => this.update({ ...this.view, saving }),
      onRefused: (write) => this.refused(write),
      onFilled: (write, filled) => this.filled(write, filled),
      onAdded: (lid, id) => this.ids.set(lid, id),
    });
  }

  /**
   * Takes the answers the server sent, once they were read later than those that are kept: another owner may have
   * changed them since, or a publication what they are shown as. They are left when they lack some answers, which are
   * yet to be saved or were saved since they were read: it tells so, for them to be asked for again later. What the
   * server refused is kept over them, for the user to correct it.
   */
  receive(sent: SentAnswers, correction: SentCorrection | null = null): boolean {
    // Going back in the browser's history shows the page as it was, with answers older than those that are kept.
    if (sent.read_at <= this.readAt) return true;
    if (this.autosave.hasPending() || sent.read_at <= this.autosave.lastSavedAt()) return false;

    const answers = answersOf(sent);
    const refused = this.refusedAnswers(answers);

    this.sequence = sent.sequence;
    this.readAt = sent.read_at;
    this.autosave.keepRefused(new Map(refused.map(({ refusedAs, key }) => [refusedAs, key])));
    this.update({
      ...this.view,
      answers: {
        ...answers,
        values: { ...answers.values, ...Object.fromEntries(refused.map(({ key, shown }) => [key, shown])) },
      },
      correction: correctionOf(correction),
    });

    return true;
  }

  readonly subscribe = (listener: () => void): (() => void) => {
    this.listeners.add(listener);

    return () => this.listeners.delete(listener);
  };

  readonly current = (): FormView => this.view;

  answer(field: Pick<SchemaNode, 'id'>, row: string | null, shown: Shown | null, { isTyped = false } = {}): void {
    const key = answerKey(field.id, row);

    this.settle((conflict) => conflict.type === 'answer' && conflict.field === field.id && conflict.row === row);
    this.setAnswers(withAnswer(this.view.answers, key, shown));
    this.write({ kind: 'answer', key, value: sentValue(shown) }, { isTyped });
  }

  /** Gives up what the correction changed of the answer, for that of the latest version. */
  revertAnswer(field: Pick<SchemaNode, 'id'>, row: string | null): void {
    const key = answerKey(field.id, row);

    this.settle((conflict) => conflict.type === 'answer' && conflict.field === field.id && conflict.row === row);
    const main = this.view.correction?.main;
    const answers = withAnswer(this.view.answers, key, main?.values[key] ?? null);
    this.setAnswers(withFilled(answers, key, main?.filled?.[key] ?? null));
    this.write({ kind: 'revert_answer', key });
  }

  /** Gives up what the correction changed of the row and of what it holds, for what the latest version has of it. */
  revertRow(repetition: Pick<SchemaNode, 'id'>, key: string): void {
    const { answers, correction } = this.view;
    const inRow = ([answer]: [string, Shown]) => rowOfKey(answer) === key;
    /** The answers of the correction, with those of the latest version in the row. */
    const reverted = (corrected: Record<string, Shown> = {}, latest: Record<string, Shown> = {}) =>
      Object.fromEntries([
        ...Object.entries(corrected).filter((entry) => !inRow(entry)),
        ...Object.entries(latest).filter(inRow),
      ]);
    const row = correction?.main.rows[repetition.id]?.find((row) => row.key === key);
    const others = this.rowsOf(repetition).filter((row) => row.key !== key);

    this.settle((conflict) => isAboutRow(conflict, key));
    this.setAnswers({
      values: reverted(answers.values, correction?.main.values),
      filled: reverted(answers.filled, correction?.main.filled),
      rows: { ...answers.rows, [repetition.id]: row ? inOrder([...others, row]) : others },
    });
    // What waits to be sent of the row is given up too.
    this.autosave.drop(
      (write) =>
        (write.kind === 'answer' && rowOfKey(write.key) === key) || (write.kind === 'change_row' && write.row === key),
    );
    this.write({ kind: 'revert_row', repetition: repetition.id, row: key });
  }

  /** Puts back a row that the latest version no longer has, with what the correction changed in it. */
  restoreDeletedRow({ repetition, row, position, values }: Extract<Conflict, { type: 'row_deleted' }>): void {
    const { answers } = this.view;
    const held = Object.entries(values).map(([field, shown]) => [answerKey(field, row), shown]);

    this.settle((conflict) => conflict.type === 'row_deleted' && conflict.row === row);
    this.setAnswers({ ...answers, values: { ...answers.values, ...Object.fromEntries(held) } });
    this.restoreRow({ id: repetition }, { key: row, position });
  }

  /** Puts the row at the position, as when it was moved in the latest version as well. */
  placeRow(repetition: Pick<SchemaNode, 'id'>, key: string, position: string): void {
    this.settle((conflict) => conflict.type === 'row_moved' && conflict.row === key);
    this.setRows(
      repetition,
      inOrder(this.rowsOf(repetition).map((row) => (row.key === key ? { ...row, position } : row))),
    );
    this.write({ kind: 'change_row', repetition: repetition.id, row: key, position });
  }

  addRow(repetition: Pick<SchemaNode, 'id'>, lid: string): void {
    const row = addedRow(this.rowsOf(repetition), lid);

    this.setRows(repetition, [...this.rowsOf(repetition), row]);
    this.write({ kind: 'add_row', repetition: repetition.id, lid: row.key, position: row.position });
  }

  /** Moves the row at the index by one, and the rows that have to make room for it, when it goes between two tied. */
  moveRow(repetition: Pick<SchemaNode, 'id'>, index: number, by: -1 | 1): void {
    const rows = this.rowsOf(repetition);
    const placed = new Map(moved(rows, index, by).map(({ key, position }) => [key, position]));
    if (placed.size === 0) return;

    this.setRows(repetition, inOrder(rows.map((row) => ({ ...row, position: placed.get(row.key) ?? row.position }))));
    this.settle((conflict) => conflict.type === 'row_moved' && placed.has(conflict.row));
    for (const [key, position] of placed) {
      this.write({ kind: 'change_row', repetition: repetition.id, row: key, position });
    }
  }

  removeRow(repetition: Pick<SchemaNode, 'id'>, key: string): void {
    this.settle((conflict) => isAboutRow(conflict, key));
    this.setRows(
      repetition,
      this.rowsOf(repetition).filter((row) => row.key !== key),
    );
    this.write({ kind: 'change_row', repetition: repetition.id, row: key, deleted: true });
  }

  /** Puts back a row that was removed, with what it held: the server keeps the answers of a deleted row. */
  restoreRow(repetition: Pick<SchemaNode, 'id'>, row: Row): void {
    this.setRows(repetition, inOrder([...this.rowsOf(repetition), row]));
    this.write({ kind: 'change_row', repetition: repetition.id, row: row.key, deleted: false });
  }

  /** Saves what is still being typed, as when a field or the page is left. */
  flush(): void {
    this.autosave.flush();
  }

  /** Sends again at once what didn't reach the server, as when the connection is back. */
  resume(): void {
    this.autosave.resume();
  }

  /** Sends again what was stopped or paused, as once the server shows the form again to someone who can write to it. */
  reopen(): void {
    this.autosave.reopen();
  }

  /** Sends nothing more of the answers, as once the user is signed out. */
  discard(): void {
    this.autosave.discard();
  }

  /**
   * How the saving of the answers stands once nothing is on its way any longer: every answer saved, or what is left
   * kept from the server, as once it was stopped or the session ended. What is still being typed is to be flushed
   * first.
   */
  settled(): Promise<Snapshot> {
    const isSettled = ({ state }: Snapshot) => state !== 'saving' && state !== 'retrying';

    if (isSettled(this.view.saving)) return Promise.resolve(this.view.saving);

    return new Promise((resolve) => {
      const stop = this.subscribe(() => {
        if (!isSettled(this.view.saving)) return;

        stop();
        resolve(this.view.saving);
      });
    });
  }

  /**
   * How many changes the user made of the answers so far. What the server filled in or sent since is none of theirs,
   * though the answers are no longer the same.
   */
  edited(): number {
    return this.edits;
  }

  /**
   * Whether some answers are yet to be saved, or were refused, and can still be corrected: those of a form that was
   * stopped can't, nor those in a row that is gone.
   */
  hasUnsaved(): boolean {
    const { answers, saving } = this.view;
    const isRefused = Object.keys(saving.refused).some((key) => {
      const row = rowOfKey(key);

      return row === null
        ? key in answers.values
        : Object.values(answers.rows)
            .flat()
            .some((live) => live.key === row);
    });

    return saving.state !== 'stopped' && (isRefused || this.autosave.hasPending());
  }

  /**
   * The answers that the server refused, but for those in a row that the answers it sent don't have. Each comes with
   * the key it has in these: a row that was added here goes by its lid until then, and by its id in what is sent.
   */
  private refusedAnswers({ rows }: Answers): { refusedAs: string; key: string; shown: Shown }[] {
    const live = new Set(
      Object.values(rows)
        .flat()
        .map((row) => row.key),
    );

    return Object.entries(this.view.answers.values).flatMap(([refusedAs, shown]) => {
      if (!(refusedAs in this.view.saving.refused)) return [];

      const row = rowOfKey(refusedAs);
      if (row === null) return [{ refusedAs, key: refusedAs, shown }];

      const id = this.ids.get(row) ?? row;

      return live.has(id) ? [{ refusedAs, key: answerKey(fieldOfKey(refusedAs), id), shown }] : [];
    });
  }

  /** Takes a row the server refused away, with what was written to it since: there is nowhere for that to go. */
  private refused(write: Write): void {
    if (write.kind !== 'add_row') return;

    const { repetition, lid } = write;
    this.autosave.drop((later) =>
      later.kind === 'answer' ? rowOfKey(later.key) === lid : later.kind === 'change_row' && later.row === lid,
    );
    this.setRows(
      { id: repetition },
      this.rowsOf({ id: repetition }).filter((row) => row.key !== lid),
    );
  }

  /**
   * Takes what the server filled in other fields with, once it saved a choice. An answer given to one since is kept,
   * being on its way, and so is one the server refused of a field that nothing filled in.
   */
  private filled(write: Write, fields: FilledFields): void {
    if (write.kind !== 'answer' && write.kind !== 'revert_answer') return;

    const row = rowOfKey(write.key);
    // What the row holds is given up.
    if (row !== null && this.autosave.isWaiting((later) => later.kind === 'revert_row' && later.row === row)) return;

    const main = this.view.correction?.main;
    let { answers } = this.view;

    for (const [field, state] of Object.entries(fields)) {
      const key = answerKey(field, row);
      const value = state ? state.value : (main?.values[key] ?? null);
      const filled = state ? state.filled : (main?.filled?.[key] ?? null);
      const isAnsweredSince = this.autosave.isWaiting(
        (later) => (later.kind === 'answer' || later.kind === 'revert_answer') && later.key === key,
      );

      answers = withFilled(answers, key, filled);
      if (isAnsweredSince || (filled === null && key in this.view.saving.refused)) continue;

      answers = withAnswer(answers, key, value);
      this.autosave.forgetRefused(key);
      if (!state?.in_conflict) {
        this.settle((conflict) => conflict.type === 'answer' && conflict.field === field && conflict.row === row);
      }
    }

    this.setAnswers(answers);
  }

  /** Saves a change that the user made of the answers. */
  private write(write: Write, options?: { isTyped?: boolean }): void {
    this.edits += 1;
    this.autosave.write(write, this.sequence, options);
  }

  /** Takes off the conflicts that a write settles: it says it was made from what the latest version has. */
  private settle(isSettled: (conflict: Conflict) => boolean): void {
    const { correction } = this.view;
    if (!correction?.conflicts.some(isSettled)) return;

    const conflicts = correction.conflicts.filter((conflict) => !isSettled(conflict));
    this.update({ ...this.view, correction: { ...correction, conflicts } });
  }

  private rowsOf(repetition: Pick<SchemaNode, 'id'>) {
    return this.view.answers.rows[repetition.id] ?? [];
  }

  private setRows(repetition: Pick<SchemaNode, 'id'>, rows: Answers['rows'][string]): void {
    const { answers } = this.view;

    this.setAnswers({ ...answers, rows: { ...answers.rows, [repetition.id]: rows } });
  }

  private setAnswers(answers: Answers): void {
    this.update({ ...this.view, answers });
  }

  private update(view: FormView): void {
    this.view = view;
    for (const listener of this.listeners) listener();
  }
}

function correctionOf(sent: SentCorrection | null): FormView['correction'] {
  return sent && { main: answersOf(sent.main), conflicts: sent.conflicts };
}

const forms = new Map<string, FormState>();
/** The user the forms are kept for. */
let keptFor: string | null = null;
let isWatching = false;

/**
 * Warns before the tab is closed on answers that aren't saved, and sends again at once what didn't go through when the
 * connection is back. The forms outlive their pages, so this is done for them all, whichever page is shown.
 */
function watch(): void {
  if (isWatching || typeof window === 'undefined') return;
  isWatching = true;

  window.addEventListener('beforeunload', (event) => {
    // A number is only given once its field is left.
    if (document.activeElement instanceof HTMLElement) document.activeElement.blur();
    for (const form of forms.values()) form.flush();
    if ([...forms.values()].some((form) => form.hasUnsaved())) event.preventDefault();
  });
  window.addEventListener('online', () => {
    for (const form of forms.values()) form.resume();
  });
}

/**
 * The form of the application, whose answers are saved under the path, kept since the tab first showed it to the user: with what the server sent then, the
 * first time. Each correction has a form of its own. Those kept for another user are forgotten.
 */
export function formOf(
  user: string | null,
  path: string,
  sent: SentAnswers,
  send: (request: Request) => Promise<Outcome>,
  correction: SentCorrection | null = null,
): FormState {
  if (user !== keptFor) forgetForms();
  keptFor = user;

  const kept = correction?.id ?? path;
  const known = forms.get(kept);
  if (known) return known;

  const form = new FormState(path, sent, send, correction);
  forms.set(kept, form);
  watch();

  return form;
}

/**
 * Forgets the forms that are kept, and sends nothing more of their answers, as once the user is signed out: what
 * waited would otherwise be sent with the session of whoever signs in next in the tab.
 */
export function forgetForms(): void {
  for (const form of forms.values()) form.discard();
  forms.clear();
}
