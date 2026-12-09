import { useLingui } from '@lingui/react/macro';

import { TextField } from './TextField';

interface Props {
  defaults?: { name: string; description: string | null };
}

/** The name and description fields shared by the forms that add and edit an organization or a team. */
export function DetailsFields({ defaults }: Props) {
  const { t } = useLingui();

  return (
    <>
      <TextField
        label={t({ comment: 'Label of the field for the name of an organisation or a team', message: 'Name' })}
        name="name"
        defaultValue={defaults?.name}
        isRequired
        autoFocus
      />
      <TextField
        label={t({
          comment: 'Label of the field for the description of an organisation or a team',
          message: 'Description',
        })}
        name="description"
        defaultValue={defaults?.description ?? undefined}
        multiline
      />
    </>
  );
}
