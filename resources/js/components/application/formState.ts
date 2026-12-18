import type { SchemaNode } from '../schema/types';
import {
  type Answers,
  answerKey,
  answersOf,
  type Row,
  rowOfKey,
  type SentAnswers,
  type Shown,
  sentValue,
  withAnswer,
} from './answers';
import { Autosave, type Outcome, type Request, type Snapshot, type Write } from './autosave';
import { addedRow, inOrder, moved } from './rows';

export interface FormView {
  answers: Answers;
  saving: Snapshot;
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
  private readonly autosave: Autosave;
  private readonly listeners = new Set<() => void>();

  constructor(application: string, sent: SentAnswers, send: (request: Request) => Promise<Outcome>) {
    this.sequence = sent.sequence;
    this.view = {
      answers: answersOf(sent),
      saving: { state: 'saved', refused: {}, stopped: null, isOutdated: false },
    };
    this.autosave = new Autosave({
      send,
      application,
      onChange: (saving) => this.update({ ...this.view, saving }),
      onRefused: (write) => this.refused(write),
    });
  }

  /** The answers the server sent, once they are of a later sequence than those that are kept. */
  receive(sent: SentAnswers): void {
    if (sent.sequence === this.sequence) return;

    this.sequence = sent.sequence;
    this.update({ ...this.view, answers: answersOf(sent) });
  }

  readonly subscribe = (listener: () => void): (() => void) => {
    this.listeners.add(listener);

    return () => this.listeners.delete(listener);
  };

  readonly current = (): FormView => this.view;

  answer(field: Pick<SchemaNode, 'id'>, row: string | null, shown: Shown | null, { isTyped = false } = {}): void {
    const key = answerKey(field.id, row);

    this.setAnswers(withAnswer(this.view.answers, key, shown));
    this.autosave.write({ kind: 'answer', key, value: sentValue(shown) }, this.sequence, { isTyped });
  }

  addRow(repetition: Pick<SchemaNode, 'id'>, lid: string): void {
    const row = addedRow(this.rowsOf(repetition), lid);

    this.setRows(repetition, [...this.rowsOf(repetition), row]);
    this.autosave.write(
      { kind: 'add_row', repetition: repetition.id, lid: row.key, position: row.position },
      this.sequence,
    );
  }

  /** Moves the row at the index by one, and the rows that have to make room for it, when it goes between two tied. */
  moveRow(repetition: Pick<SchemaNode, 'id'>, index: number, by: -1 | 1): void {
    const rows = this.rowsOf(repetition);
    const placed = new Map(moved(rows, index, by).map(({ key, position }) => [key, position]));
    if (placed.size === 0) return;

    this.setRows(repetition, inOrder(rows.map((row) => ({ ...row, position: placed.get(row.key) ?? row.position }))));
    for (const [key, position] of placed) {
      this.autosave.write({ kind: 'change_row', row: key, position }, this.sequence);
    }
  }

  removeRow(repetition: Pick<SchemaNode, 'id'>, key: string): void {
    this.setRows(
      repetition,
      this.rowsOf(repetition).filter((row) => row.key !== key),
    );
    this.autosave.write({ kind: 'change_row', row: key, deleted: true }, this.sequence);
  }

  /** Puts back a row that was removed, with what it held: the server keeps the answers of a deleted row. */
  restoreRow(repetition: Pick<SchemaNode, 'id'>, row: Row): void {
    this.setRows(repetition, inOrder([...this.rowsOf(repetition), row]));
    this.autosave.write({ kind: 'change_row', row: row.key, deleted: false }, this.sequence);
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

  /** Whether some answers are yet to be saved, and can still be: those of a form that was stopped can't. */
  hasUnsaved(): boolean {
    return this.view.saving.state !== 'stopped' && this.autosave.hasPending();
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
    for (const form of forms.values()) form.flush();
    if ([...forms.values()].some((form) => form.hasUnsaved())) event.preventDefault();
  });
  window.addEventListener('online', () => {
    for (const form of forms.values()) form.resume();
  });
}

/**
 * The form of the application, kept since the tab first showed it to the user: with what the server sent then, the
 * first time. Those kept for another user are forgotten.
 */
export function formOf(
  user: string | null,
  application: string,
  sent: SentAnswers,
  send: (request: Request) => Promise<Outcome>,
): FormState {
  if (user !== keptFor) forgetForms();
  keptFor = user;

  const known = forms.get(application);
  if (known) return known;

  const form = new FormState(application, sent, send);
  forms.set(application, form);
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
