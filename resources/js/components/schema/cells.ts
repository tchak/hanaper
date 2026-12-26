import { parseDate, parseDateTime } from '@internationalized/date';

import type { ChoiceOption, NodeType } from './types';

/**
 * Whether the field an option is given a cell in, which is of the type of the one it fills in, can show what the cell
 * has. Any other, such as a word for a number, may be left from when the field was of another type.
 */
export function canShow(type: NodeType, cell: string, decimals: number): boolean {
  if (cell === '') return true;

  switch (type) {
    case 'integer':
      return /^-?\d+$/.test(cell);
    case 'float':
      return /^-?\d+(\.\d+)?$/.test(cell) && (cell.split('.')[1] ?? '').length <= decimals;
    case 'date':
      return parses(parseDate, cell);
    case 'datetime':
      return parses(parseDateTime, cell);
    case 'boolean':
      return cell === 'true' || cell === 'false';
    default:
      return true;
  }
}

/** What a cell has to name the option of a choice: its value, or else its label. */
export function cellNaming(option: ChoiceOption): string {
  return option.value ?? option.label;
}

/** The option of a choice that a cell names, as the server looks it up: the one whose value it is, or else whose label. */
export function namedBy<T extends ChoiceOption>(options: T[], cell: string): T | undefined {
  const name = cell.trim();

  return options.find((option) => option.value === name) ?? options.find((option) => option.label === name);
}

/** The options a cell can name. One that has no value, and is called what another is worth, isn't told from it. */
export function nameable<T extends ChoiceOption>(options: T[]): T[] {
  return options.filter((option) => namedBy(options, cellNaming(option)) === option);
}

/** What an option fills in other fields with, once one of them is given another cell, or none. */
export function withCell(cells: Record<string, string>, field: string, cell: string): Record<string, string> {
  const { [field]: _former, ...others } = cells;

  return cell === '' ? others : { ...others, [field]: cell };
}

function parses(parse: (written: string) => unknown, cell: string): boolean {
  try {
    parse(cell);

    return true;
  } catch {
    return false;
  }
}
