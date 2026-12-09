import { useLingui } from '@lingui/react/macro';

import { TextField } from './TextField';

interface Props {
  organization?: { name: string; description: string | null };
}

/** The fields shared by the forms that add and edit an organization. */
export function OrganizationFields({ organization }: Props) {
  const { t } = useLingui();

  return (
    <>
      <TextField
        label={t({ comment: 'Label of the organisation name field', message: 'Name' })}
        name="name"
        defaultValue={organization?.name}
        isRequired
        autoFocus
      />
      <TextField
        label={t({ comment: 'Label of the organisation description field', message: 'Description' })}
        name="description"
        defaultValue={organization?.description ?? undefined}
        multiline
      />
    </>
  );
}
