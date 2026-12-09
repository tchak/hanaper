import { useLingui } from '@lingui/react/macro';

import { DetailsForm, SaveLabel } from '../../components/DetailsForm';
import { AppLayout } from '../../layouts/AppLayout';

interface Props {
  organization: {
    id: string;
    name: string;
    description: string | null;
  };
}

export default function Edit({ organization }: Props) {
  const { t } = useLingui();
  const title = t({
    comment: 'Title of the page where an organisation is renamed and described',
    message: 'Edit organisation',
  });

  return (
    <AppLayout title={title}>
      <h1 className="text-2xl font-semibold">{title}</h1>

      <DetailsForm
        action={`/organizations/${organization.id}`}
        method="patch"
        defaults={organization}
        submitLabel={<SaveLabel />}
        cancelHref={`/organizations/${organization.id}`}
      />
    </AppLayout>
  );
}
