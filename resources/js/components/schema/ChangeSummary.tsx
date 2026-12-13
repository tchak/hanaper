import { Plural, useLingui } from '@lingui/react/macro';
import { Fragment, type ReactNode } from 'react';

import type { NodeChange } from './types';

type Kind = 'added' | 'removed' | 'changed' | 'moved';

/** How many elements the changes to a form added, removed, changed and moved, in a sentence. */
export function ChangeSummary({ changes }: { changes: NodeChange[] }) {
  const { i18n } = useLingui();
  const counts: Record<Kind, number> = { added: 0, removed: 0, changed: 0, moved: 0 };

  for (const change of changes) {
    if (change.change !== 'changed') counts[change.change] += 1;
    else if (change.properties.length > 0) counts.changed += 1;
    else counts.moved += 1;
  }

  const kinds = (Object.keys(counts) as Kind[]).filter((kind) => counts[kind] > 0);
  // Only the first count says what it counts: "2 elements added, 1 removed and 3 changed".
  const parts = kinds.map((kind, index) => <Count kind={kind} count={counts[kind]} isFirst={index === 0} />);

  return <>{enumerate(parts, i18n.locale)}</>;
}

/** The parts as a list in a sentence, with the commas and the "and" of the language. */
function enumerate(parts: ReactNode[], locale: string) {
  const list = new Intl.ListFormat(locale, { type: 'conjunction' });

  return list
    .formatToParts(parts.map((_, index) => String(index)))
    .map((part, index) => (
      <Fragment key={index}>{part.type === 'element' ? parts[Number(part.value)] : part.value}</Fragment>
    ));
}

function Count({ kind, count, isFirst }: { kind: Kind; count: number; isFirst: boolean }) {
  switch (kind) {
    // Always the first count.
    case 'added':
      return (
        <Plural
          value={count}
          one="# element added"
          other="# elements added"
          comment="Starts the summary of the changes a publication made to a form, as in '2 elements added, 1 removed and 3 changed'"
        />
      );
    case 'removed':
      return isFirst ? (
        <Plural
          value={count}
          one="# element removed"
          other="# elements removed"
          comment="Starts the summary of the changes a publication made to a form, as in '1 element removed and 3 changed'"
        />
      ) : (
        <Plural
          value={count}
          other="# removed"
          comment="How many elements a publication removed from a form, after a count that names the elements, as in '2 elements added, 1 removed and 3 changed'"
        />
      );
    case 'changed':
      return isFirst ? (
        <Plural
          value={count}
          one="# element changed"
          other="# elements changed"
          comment="Starts the summary of the changes a publication made to a form, as in '3 elements changed and 1 moved': the elements whose properties were changed"
        />
      ) : (
        <Plural
          value={count}
          other="# changed"
          comment="How many elements of a form a publication changed the properties of, after a count that names the elements, as in '2 elements added, 1 removed and 3 changed'"
        />
      );
    case 'moved':
      return isFirst ? (
        <Plural
          value={count}
          one="# element moved"
          other="# elements moved"
          comment="The summary of the changes a publication made to a form, when all it did was put elements elsewhere in the form"
        />
      ) : (
        <Plural
          value={count}
          other="# moved"
          comment="How many elements a publication put elsewhere in a form, after a count that names the elements, as in '2 elements added and 1 moved'"
        />
      );
  }
}
