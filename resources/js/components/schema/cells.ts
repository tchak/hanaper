import { parseDate, parseDateTime } from '@internationalized/date';

import type { NodeType } from './types';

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
