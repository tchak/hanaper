import { Trans } from '@lingui/react/macro';

import { Breadcrumb, RepositoryBreadcrumbs } from '../../components/Breadcrumbs';
import { RoutingRuleForm, type RoutingRuleFormProps } from '../../components/routing/RoutingRuleForm';
import { AppLayout } from '../../layouts/AppLayout';

interface Props extends Omit<RoutingRuleFormProps, 'repositoryId'> {
  title: string;
  repository: {
    id: string;
    name: string;
  };
  organization: {
    id: string;
    name: string;
  };
}

export default function RoutingRule({ title, repository, organization, ...form }: Props) {
  const teamName = form.team.name;

  return (
    <AppLayout
      breadcrumbs={
        <RepositoryBreadcrumbs organization={organization} repository={repository}>
          <Breadcrumb href={`/repositories/${repository.id}/teams`}>
            <Trans comment="Breadcrumb of the page listing the teams assigned to a repository">Teams</Trans>
          </Breadcrumb>
          <Breadcrumb>
            <Trans comment="Breadcrumb of the page that says which applications go to a team; {teamName} is the team's name">
              Applications for {teamName}
            </Trans>
          </Breadcrumb>
        </RepositoryBreadcrumbs>
      }
    >
      <h1 className="text-2xl font-heading">{title}</h1>

      <RoutingRuleForm repositoryId={repository.id} {...form} />
    </AppLayout>
  );
}
