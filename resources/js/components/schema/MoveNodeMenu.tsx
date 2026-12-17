import { Trans, useLingui } from '@lingui/react/macro';
import { Move } from 'lucide-react';
import { useEffect, useRef } from 'react';

import { IconButton } from '../IconButton';
import { Menu, MenuItem } from '../Menu';
import { destinationsOf } from './moves';
import { useSchema, useSchemaEditor } from './SchemaEditorContext';
import type { SchemaNode } from './types';

interface Props {
  node: SchemaNode;
  /** The ids of the node that holds it and of the one ahead of it, if any. */
  parent: string | null;
  previous: string | null;
}

/** A button that moves a node anywhere it can go, picked from its menu. */
export function MoveNodeMenu({ node, parent, previous }: Props) {
  const { t } = useLingui();
  const { followed } = useSchemaEditor();
  const button = useRef<HTMLButtonElement>(null);
  const { id, label } = node;

  // The node can land far from where it was, in a new card when something else holds it: the focus goes after it.
  useEffect(() => {
    if (followed.current !== id) return;

    followed.current = null;
    button.current?.focus();
    button.current?.scrollIntoView({ block: 'nearest' });
  }, [followed, id, parent, previous]);

  return (
    <Menu
      trigger={
        <IconButton
          ref={button}
          label={t({
            comment:
              'Accessible name of the button on an element of a form that opens the list of the places it can be moved to; {label} is the element',
            message: `Move ${label} elsewhere`,
          })}
          tooltip={t({
            comment:
              'Tooltip of the button on an element of a form that opens the list of the places it can be moved to',
            message: 'Move elsewhere',
          })}
        >
          <Move className="size-4" />
        </IconButton>
      }
      empty={
        <Trans comment="In place of the list of the places an element of a form can be moved to, when there are none">
          There is nowhere else to move it.
        </Trans>
      }
    >
      <Destinations node={node} />
    </Menu>
  );
}

/** It takes going through the whole schema, which is left until the menu is open. */
function Destinations({ node }: { node: SchemaNode }) {
  const { t } = useLingui();
  const { nodes, numbers } = useSchema();
  const { limits, move } = useSchemaEditor();

  return destinationsOf(nodes, node, limits).map(({ parent, after, depth }) => {
    const anchor = after ?? parent;
    const number = anchor && numbers.get(anchor.id);
    const label = number ? `${number} ${anchor.label}` : anchor?.label;

    return (
      <MenuItem
        key={after ? `after ${after.id}` : `in ${parent?.id}`}
        id={after ? `after ${after.id}` : `in ${parent?.id}`}
        textValue={
          anchor?.label ?? t({ comment: 'The form itself, as a place to move an element to', message: 'Form' })
        }
        onAction={() => move(node, parent?.id ?? null, after?.id ?? null, true)}
      >
        <span className="flex w-80 items-baseline gap-3" style={{ paddingLeft: `${depth}rem` }}>
          <span className="min-w-0 flex-1 truncate">
            {after ? (
              <Trans comment="Place an element of a form can be moved to: right after another element, {label}">
                After {label}
              </Trans>
            ) : parent ? (
              <Trans comment="Place an element of a form can be moved to: ahead of all that a section, {label}, holds">
                At the start of {label}
              </Trans>
            ) : (
              <Trans comment="Place an element of a form can be moved to: ahead of all the others">
                At the start of the form
              </Trans>
            )}
          </span>
          {anchor && <code className="shrink-0 text-xs text-fg-subtle">{anchor.id}</code>}
        </span>
      </MenuItem>
    );
  });
}
