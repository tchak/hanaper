import { Trans, useLingui } from '@lingui/react/macro';

import { DetailsForm } from '../../../components/DetailsForm';
import { AppLayout } from '../../../layouts/AppLayout';

interface Props {
  organization: {
    id: string;
    name: string;
  };
}

export default function Create({ organization }: Props) {
  const { t } = useLingui();
  const { id, name } = organization;
  const title = t({
    context: 'page title',
    comment: 'Title of the new repository form page',
    message: 'Add repository',
  });

  return (
    <AppLayout title={title}>
      <div className="flex flex-col gap-2">
        <h1 className="text-2xl font-semibold">{title}</h1>
        <p className="text-sm text-zinc-600 dark:text-zinc-400">
          <Trans comment="{name} is the organisation's name">
            The repository will belong to {name}. You can assign teams to it once it exists.
          </Trans>
        </p>
      </div>

      <DetailsForm
        action={`/organizations/${id}/repositories`}
        method="post"
        submitLabel={
          <Trans context="button" comment="Button that submits the new repository form">
            Add repository
          </Trans>
        }
        cancelHref={`/organizations/${id}`}
      />
    </AppLayout>
  );
}
