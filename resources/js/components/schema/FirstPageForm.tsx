import { Trans, useLingui } from '@lingui/react/macro';

import { Button } from '../Button';
import { Card } from '../Card';
import { Form } from '../Form';
import { muted } from '../styles';
import { TextField } from '../TextField';
import { useSchemaEditor } from './SchemaEditorContext';

/** The form that names the first page, in place of the pages of a form that has none. */
export function FirstPageForm() {
  const { t } = useLingui();
  const { repositoryId } = useSchemaEditor();

  return (
    <Card>
      <Form
        action={`/repositories/${repositoryId}/nodes`}
        method="post"
        options={{ preserveScroll: true }}
        className="flex flex-col gap-4"
      >
        {({ processing, errors }) => (
          <>
            <p className={muted}>
              <Trans comment="Above the field that names the first page of a form that is still empty">
                The form is empty. Start with its first page: you can add others later.
              </Trans>
            </p>
            {errors.node && (
              <p role="alert" className="text-sm text-error">
                {errors.node}
              </p>
            )}
            <input type="hidden" name="kind" value="page" />
            <TextField
              name="label"
              label={t({
                comment: 'Label of the field for the label of the first page of a form',
                message: 'Page label',
              })}
              isRequired
            />
            <Button type="submit" isPending={processing} className="self-start">
              <Trans comment="Button that adds the first page of a form, once it is named">Add page</Trans>
            </Button>
          </>
        )}
      </Form>
    </Card>
  );
}
