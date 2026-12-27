import { Plural, Trans, useLingui } from '@lingui/react/macro';
import { Trash2 } from 'lucide-react';
import { useState } from 'react';

import { ConfirmDialog } from '../ConfirmDialog';
import { IconButton } from '../IconButton';
import { Radio, RadioGroup } from '../RadioGroup';
import { dependentsOf } from './conditions';
import { useSchema, useSchemaEditor } from './SchemaEditorContext';
import { count, type SchemaNode } from './types';

interface Props {
  node: SchemaNode;
  /** For a page, the one that what it holds can go to: the one ahead of it or, for the first, the one after it. */
  neighbour?: SchemaNode | null;
}

/**
 * The button that removes a node, once confirmed. What a section or a field set holds can stay in its place, and what a
 * page holds can go to another; what a repetition holds goes with it, as it can't leave the repetition.
 */
export function RemoveNodeDialog({ node, neighbour = null }: Props) {
  const { t } = useLingui();
  const { repositoryId, onHttpException } = useSchemaEditor();
  const [children, setChildren] = useState('lift');

  const { label } = node;
  const held = count(node.children);
  const isPage = node.type === 'page';
  const canKeep = held > 0 && (node.type === 'section' || node.type === 'field_set' || neighbour !== null);
  const fate = held === 0 ? 'restrict' : canKeep ? children : 'remove';

  // What goes with it is what the dialog tells of: the server refuses once it holds something else.
  const query = new URLSearchParams({ children: fate, ...(fate === 'remove' && { held: String(held) }) });

  return (
    <ConfirmDialog
      trigger={
        <IconButton
          label={t({
            comment: 'Accessible name of the button on an element of a form that removes it; {label} is the element',
            message: `Remove ${label}`,
          })}
          tooltip={t({
            comment: 'Tooltip of the button on an element of a form that removes it',
            message: 'Remove',
          })}
        >
          <Trash2 className="size-4" />
        </IconButton>
      }
      title={isPage ? t`Remove this page?` : t`Remove this element?`}
      confirmLabel={
        isPage
          ? t({ comment: 'Button that confirms a page should be removed from a form', message: 'Remove page' })
          : t({
              comment: 'Button that confirms an element should be removed from a form',
              message: 'Remove element',
            })
      }
      action={`/repositories/${repositoryId}/nodes/${node.id}?${query}`}
      method="delete"
      options={{ preserveScroll: true }}
      onHttpException={onHttpException}
      // What was picked the last time, and cancelled, isn't what is meant this time.
      onOpenChange={(isOpen) => isOpen && setChildren('lift')}
      fields={
        canKeep && (
          <RadioGroup
            value={children}
            onChange={setChildren}
            label={t({
              comment:
                'Label of the choice, when removing a page or a section of a form, of what becomes of the elements it holds',
              message: 'What it holds',
            })}
          >
            <Radio value="lift">
              {neighbour ? (
                <Trans comment="Choice when removing a page of a form: its elements go to another page, {0}">
                  Move it to {neighbour.label}
                </Trans>
              ) : (
                <Trans comment="Choice when removing a section of a form: its elements stay in the form, where the section was">
                  Keep it in the form
                </Trans>
              )}
            </Radio>
            <Radio value="remove">
              <Trans comment="Choice when removing a page or a section of a form: its elements are removed with it">
                Remove it too
              </Trans>
            </Radio>
          </RadioGroup>
        )
      }
    >
      {held === 0 ? (
        <Trans comment="{label} is the element of a form being removed">{label} will be removed from the form.</Trans>
      ) : canKeep ? (
        <Plural
          value={held}
          one={`${label} holds # element.`}
          other={`${label} holds # elements.`}
          comment="{label} is the page or the section of a form being removed"
        />
      ) : (
        <Plural
          value={held}
          one={`${label} will be removed from the form, with the element it holds.`}
          other={`${label} will be removed from the form, with the # elements it holds.`}
          comment="{label} is the page or the repetition of a form being removed"
        />
      )}
      {node.condition && fate === 'lift' && (
        <>
          {' '}
          <Trans comment="In the dialog that removes a page or a section of a form that is shown under a condition, when what it holds stays in the form">
            What it holds will no longer depend on its condition.
          </Trans>
        </>
      )}
      <Dependents node={node} withChildren={fate !== 'lift'} />
    </ConfirmDialog>
  );
}

/**
 * How many other nodes are shown depending on what is removed. It takes going through the whole schema, which is left
 * until the dialog is open.
 */
function Dependents({ node, withChildren }: { node: SchemaNode; withChildren: boolean }) {
  const { nodes } = useSchema();
  const dependents = dependentsOf(nodes, node, withChildren).length;

  if (dependents === 0) return null;

  return (
    <>
      {' '}
      <Plural
        value={dependents}
        one="# other element is shown depending on what is removed: its condition will be left to complete."
        other="# other elements are shown depending on what is removed: their conditions will be left to complete."
        comment="In the dialog that removes an element of a form, when the conditions of other elements look at it or at what it holds"
      />
    </>
  );
}
