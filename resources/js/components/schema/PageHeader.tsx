import { useLingui } from '@lingui/react/macro';
import { ArrowLeft, ArrowRight, SlidersHorizontal } from 'lucide-react';

import { IconButton } from '../IconButton';
import { ConditionMarks, NodeCondition } from './ConditionMarks';
import { RemoveNodeDialog } from './RemoveNodeDialog';
import { useSchemaEditor } from './SchemaEditorContext';
import type { SchemaNode } from './types';
import { useMoveFocus } from './useMoveFocus';

interface Props {
  pages: SchemaNode[];
  /** The place of the page among them. */
  index: number;
}

/** What a page of the form is, above what it holds, and the buttons that change it. */
export function PageHeader({ pages, index }: Props) {
  const { t } = useLingui();
  const { edit, move } = useSchemaEditor();
  const page = pages[index];
  const { label } = page;
  const previous = pages[index - 1] ?? null;
  const next = pages[index + 1] ?? null;
  const { back, forth, moved, stayed } = useMoveFocus(previous?.id ?? null, next?.id ?? null);

  function moveAfter(sibling: SchemaNode | undefined) {
    if (move(page, null, sibling?.id ?? null, { onFailure: stayed })) moved();
  }

  return (
    <div className="flex items-start justify-between gap-3">
      <div className="flex min-w-0 flex-1 flex-col gap-1">
        <div className="flex flex-wrap items-center gap-2">
          <h2 className="text-lg font-heading wrap-anywhere">{label}</h2>
          <ConditionMarks node={page} />
        </div>
        {page.description && <p className="text-sm whitespace-pre-line text-fg-muted">{page.description}</p>}
        {page.condition && <NodeCondition condition={page.condition} />}
      </div>
      <div className="flex shrink-0 items-center gap-1">
        <IconButton
          ref={back}
          isDisabled={previous === null}
          onPress={() => moveAfter(pages[index - 2])}
          label={t({
            comment:
              'Accessible name of the button on a page of a form that moves it before the previous page; {label} is the page',
            message: `Move page ${label} earlier`,
          })}
          tooltip={t({
            comment: 'Tooltip of the button on a page of a form that moves it before the previous page',
            message: 'Move earlier',
          })}
        >
          <ArrowLeft className="size-4" />
        </IconButton>
        <IconButton
          ref={forth}
          isDisabled={next === null}
          onPress={() => moveAfter(next ?? undefined)}
          label={t({
            comment:
              'Accessible name of the button on a page of a form that moves it after the next page; {label} is the page',
            message: `Move page ${label} later`,
          })}
          tooltip={t({
            comment: 'Tooltip of the button on a page of a form that moves it after the next page',
            message: 'Move later',
          })}
        >
          <ArrowRight className="size-4" />
        </IconButton>
        <RemoveNodeDialog node={page} neighbour={previous ?? next} />
        <IconButton
          onPress={() => edit(page, null)}
          label={t({
            comment: 'Accessible name of the button on a page of a form that opens its properties; {label} is the page',
            message: `Properties of page ${label}`,
          })}
          tooltip={t({
            comment: 'Tooltip of the button on a page of a form that opens its properties',
            message: 'Page properties',
          })}
        >
          <SlidersHorizontal className="size-4" />
        </IconButton>
      </div>
    </div>
  );
}
