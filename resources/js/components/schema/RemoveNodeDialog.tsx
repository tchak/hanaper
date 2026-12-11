import { Plural, Trans, useLingui } from '@lingui/react/macro';
import { Trash2 } from 'lucide-react';
import { useState } from 'react';

import { ConfirmDialog } from '../ConfirmDialog';
import { IconButton } from '../IconButton';
import { Radio, RadioGroup } from '../RadioGroup';
import { useSchemaEditor } from './SchemaEditorContext';
import { count, type SchemaNode } from './types';

/**
 * The button that removes a node, once confirmed. What a section holds can stay in its place; what a repetition
 * holds goes with it, as it can't leave the repetition.
 */
export function RemoveNodeDialog({ node }: { node: SchemaNode }) {
  const { t } = useLingui();
  const { repositoryId, isBusy } = useSchemaEditor();
  const [children, setChildren] = useState('lift');

  const { label } = node;
  const held = count(node.children);
  const canKeep = held > 0 && node.type === 'section';
  const fate = held === 0 ? 'restrict' : canKeep ? children : 'remove';

  return (
    <ConfirmDialog
      trigger={
        <IconButton
          isDisabled={isBusy}
          label={t({
            comment: 'Accessible name of the button on an element of a form that removes it; {label} is the element',
            message: `Remove ${label}`,
          })}
        >
          <Trash2 className="size-4" />
        </IconButton>
      }
      title={t`Remove this element?`}
      confirmLabel={t({
        comment: 'Button that confirms an element should be removed from a form',
        message: 'Remove element',
      })}
      action={`/repositories/${repositoryId}/nodes/${node.id}?children=${fate}`}
      method="delete"
      options={{ preserveScroll: true }}
      fields={
        canKeep && (
          <RadioGroup
            value={children}
            onChange={setChildren}
            label={t({
              comment:
                'Label of the choice, when removing a section of a form, of what becomes of the elements in the section',
              message: 'What it holds',
            })}
          >
            <Radio value="lift">
              <Trans comment="Choice when removing a section of a form: its elements stay in the form, where the section was">
                Keep it in the form
              </Trans>
            </Radio>
            <Radio value="remove">
              <Trans comment="Choice when removing a section of a form: its elements are removed with it">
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
          comment="{label} is the section of a form being removed"
        />
      ) : (
        <Plural
          value={held}
          one={`${label} will be removed from the form, with the element it holds.`}
          other={`${label} will be removed from the form, with the # elements it holds.`}
          comment="{label} is the repetition of a form being removed"
        />
      )}
    </ConfirmDialog>
  );
}
