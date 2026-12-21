import type { I18n } from '@lingui/core';
import { msg } from '@lingui/core/macro';

import { dateAsWritten } from '../schema/dates';
import type { SchemaNode } from '../schema/types';
import { quantity } from '../schema/units';
import { isBlank, type Shown } from './answers';

const yes = msg({ comment: 'A switch of an application that was on, in the summary of its answers', message: 'Yes' });
const no = msg({ comment: 'A switch of an application that was off, in the summary of its answers', message: 'No' });

/**
 * An answer as it is read once the application is submitted: a number in its unit, a date as it was written, the
 * labels of the options in their order. None for a field without one.
 */
export function writtenAnswer(i18n: I18n, field: Pick<SchemaNode, 'unit'>, shown: Shown | null): string | null {
  if (shown === null) return null;

  switch (shown.type) {
    case 'text':
      return isBlank(shown.value) ? null : shown.value;
    case 'integer':
    case 'float':
      return quantity(i18n, shown.value, field.unit ?? null);
    case 'date':
    case 'datetime':
      return dateAsWritten(i18n, shown.value);
    case 'boolean':
      return i18n._(shown.value ? yes : no);
    case 'choice':
      return shown.value.label;
    case 'choice_list':
      return shown.value.length === 0
        ? null
        : new Intl.ListFormat(i18n.locale, { type: 'conjunction' }).format(shown.value.map((option) => option.label));
  }
}
