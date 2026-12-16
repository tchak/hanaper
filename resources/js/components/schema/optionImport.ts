import type { OptionRow } from './nodeForm';
import type { Fill, NodeType } from './types';

/** What a choice does with the options it has when it takes others: gives them up, or keeps them all. */
export type ImportMode = 'replace' | 'add';

/**
 * A list of options the server read and keeps, for a choice to take when it is saved: how many it has, the first of
 * them, and what either way of taking it makes of the options the choice has.
 */
export interface StagedImport {
  id: string;
  count: number;
  first: string[];
  replace: { kept: number; added: number; removed: number };
  add: { added: number; skipped: number };
  /** The fields that picking one of its options fills in. */
  fills: StagedFill[];
}

/** A field an import fills in, and how many of the cells that are to fill it in have nothing it takes. */
export interface StagedFill extends Fill {
  unread: number;
}

/**
 * What a file is made of: how many columns it has, its first rows, and the types of the fields that each column can
 * fill in, going by its first row and by the others.
 */
export interface FilePreview {
  columns: number;
  rows: string[][];
  types: { first: NodeType[][]; others: NodeType[][] };
}

/**
 * A column of a file: what its first row calls it, when that row names the columns, its first cells, and the types of
 * the fields it can fill in.
 */
export interface FileColumn {
  index: number;
  header: string | null;
  cells: string[];
  types: NodeType[];
}

/** An option as an import is told apart from it. */
export interface ListedOption {
  label: string;
  value: string;
}

/** What an option set tells of itself to a page that doesn't list its options. */
export interface OptionSetSummary {
  id: string;
  count: number;
  first: string[];
}

/** The columns of a file, to pick those of the options from. */
export function columnsOf({ columns, rows, types }: FilePreview, hasHeader: boolean): FileColumn[] {
  const [first, ...rest] = rows;
  const body = hasHeader ? rest : rows;

  return Array.from({ length: columns }, (_, index) => ({
    index,
    header: hasHeader ? first?.[index] || null : null,
    cells: body.map((row) => row[index] ?? ''),
    types: types.others[index].filter((type) => hasHeader || types.first[index].includes(type)),
  }));
}

/** Whether anything was written of the option. A row that was left blank gives way to an import. */
export function isFilledIn({ label, value }: Pick<OptionRow, 'label' | 'value'>): boolean {
  return label.trim() !== '' || value.trim() !== '';
}

/** The options a form lists, for an import to be told apart from. */
export function listedOf(rows: OptionRow[]): ListedOption[] {
  return rows.filter(isFilledIn).map(({ label, value }) => ({ label: label.trim(), value: value.trim() }));
}

/**
 * The options as a request that carries a file sends them: each field under the place of its option. Left to itself,
 * such a request names the fields of every option alike, and nothing tells which label goes with which value.
 */
export function listedFields(listed: ListedOption[]): Record<string, string> {
  return Object.fromEntries(
    listed.flatMap(({ label, value }, place) => [
      [`listed[${place}][label]`, label],
      [`listed[${place}][value]`, value],
    ]),
  );
}

/** How many options the choice had when the import was read. */
export function countBefore({ replace }: StagedImport): number {
  return replace.kept + replace.removed;
}

/** How many options the choice has once it takes the import. */
export function countAfter(staged: StagedImport, mode: ImportMode): number {
  return mode === 'replace' ? staged.count : countBefore(staged) + staged.add.added;
}
