import { useLingui } from '@lingui/react/macro';

import { DetailsForm, SaveLabel } from '../../components/DetailsForm';
import { AppLayout } from '../../layouts/AppLayout';

interface Props {
  team: {
    id: string;
    name: string;
    description: string | null;
  };
}

export default function Edit({ team }: Props) {
  const { t } = useLingui();
  const title = t({ comment: 'Title of the page where a team is renamed and described', message: 'Edit team' });

  return (
    <AppLayout title={title}>
      <h1 className="text-2xl font-semibold">{title}</h1>

      <DetailsForm
        action={`/teams/${team.id}`}
        method="patch"
        defaults={team}
        submitLabel={<SaveLabel />}
        cancelHref={`/teams/${team.id}`}
      />
    </AppLayout>
  );
}
