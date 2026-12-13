import { Trans, useLingui } from '@lingui/react/macro';

import { type ApplicationState, ApplicationStateBadge } from '../../components/ApplicationStateBadge';
import { Badge } from '../../components/Badge';
import { Link } from '../../components/Link';
import { type RepositoryState, RepositoryStateBadge } from '../../components/RepositoryStateBadge';
import type { AggregateFillable } from '../../components/schema/types';
import { Section } from '../../components/Section';
import { Cell, Collection, Column, Row, Table, TableBody, TableHeader } from '../../components/Table';
import { AppLayout } from '../../layouts/AppLayout';

interface Application {
  id: string;
  state: ApplicationState;
  submitted_at: string;
  /** The email address of the owner who submitted the application. */
  submitted_by: string;
  /** The name of the team the application was submitted to. */
  team: string;
}

interface Props {
  repository: {
    id: string;
    name: string;
    description: string | null;
    state: RepositoryState;
  };
  organization: {
    id: string;
    name: string;
  };
  /** The applications submitted to the user's teams, the latest first. Drafts are left out. */
  applications: Application[];
  /**
   * What the form asks to be filled in, which the table has a column for. The applications answer the form as it
   * was when they were started, so what it no longer asks for keeps its column.
   */
  columns: AggregateFillable[];
  /** Whether the form was ever published, and so has a history to show. */
  has_history: boolean;
  /** Members of the repository's teams review its applications; members of its organization manage it. */
  can: {
    update: boolean;
  };
}

const muted = 'text-sm text-fg-muted';

export default function Show({ repository, organization, applications, columns, has_history, can }: Props) {
  const { t, i18n } = useLingui();
  const { id, name } = repository;
  const dates = new Intl.DateTimeFormat(i18n.locale, { dateStyle: 'long', timeStyle: 'short' });

  return (
    <AppLayout title={name}>
      <div className="flex items-start justify-between gap-4">
        <div className="flex flex-col gap-2">
          <span className={muted}>{organization.name}</span>
          <h1 className="flex items-center gap-3 text-2xl font-heading">
            {name}
            <RepositoryStateBadge state={repository.state} />
          </h1>
          {repository.description && (
            <p className={`${muted} max-w-prose whitespace-pre-line`}>{repository.description}</p>
          )}
        </div>
        <div className="flex flex-wrap items-center justify-end gap-3">
          {has_history && (
            <Link href={`/repositories/${id}/revisions`} variant="secondary">
              <Trans comment="Link on the page listing a repository's applications, to the list of what each publication changed of the form applicants fill in">
                Form history
              </Trans>
            </Link>
          )}
          {can.update && (
            <Link href={`/organizations/${organization.id}/repositories/${id}`} variant="secondary">
              <Trans comment="Link on the page listing a repository's applications, to the page where the organisation's members change the repository; a verb">
                Manage
              </Trans>
            </Link>
          )}
        </div>
      </div>

      <Section
        title={
          <Trans comment="Heading above the table of the applications, as for a job or a grant, that were submitted to a repository">
            Submitted applications
          </Trans>
        }
      >
        <Table aria-label={t`Submitted applications`}>
          <TableHeader>
            <Column isRowHeader minWidth={300}>
              <Trans comment="Column of the applications table holding the identifier of each application">ID</Trans>
            </Column>
            <Column width={140}>
              <Trans comment="Column of the applications table holding how far each application is in its review, such as submitted or approved">
                State
              </Trans>
            </Column>
            <Column minWidth={220}>
              <Trans comment="Column of the applications table holding the date and time each application was submitted">
                Submitted at
              </Trans>
            </Column>
            <Column minWidth={220}>
              <Trans comment="Column of the applications table holding the email address of the user who submitted each application">
                Submitted by
              </Trans>
            </Column>
            <Column minWidth={140}>
              <Trans comment="Column of the applications table holding the name of the team each application was submitted to">
                Team
              </Trans>
            </Column>
            <Collection items={columns}>
              {(column) => (
                <Column minWidth={column.removed ? 280 : 200}>
                  <FillableHeading column={column} />
                </Column>
              )}
            </Collection>
          </TableHeader>
          <TableBody
            items={applications}
            renderEmptyState={() => t`No application has been submitted to your teams yet.`}
          >
            {(application) => (
              <Row>
                <Cell>
                  <span className="font-mono text-xs">{application.id}</span>
                </Cell>
                <Cell>
                  <ApplicationStateBadge state={application.state} />
                </Cell>
                <Cell>{dates.format(new Date(application.submitted_at))}</Cell>
                <Cell>{application.submitted_by}</Cell>
                <Cell>{application.team}</Cell>
                {/* The applications don't hold what they were filled in with yet. */}
                <Collection items={columns}>{() => <Cell>{null}</Cell>}</Collection>
              </Row>
            )}
          </TableBody>
        </Table>
      </Section>
    </AppLayout>
  );
}

/** What heads the column of something the form asks or asked for: its label, which the sections it is in go with. */
function FillableHeading({ column }: { column: AggregateFillable }) {
  const place = [...column.path, column.label].join(' › ');

  return (
    <span className="flex items-center gap-2" title={place}>
      <span className={`truncate ${column.removed ? 'line-through' : ''}`}>{column.label}</span>
      {column.removed && (
        <Badge>
          <Trans comment="Marks a column of the applications table for something the form applicants fill in no longer asks for">
            Removed
          </Trans>
        </Badge>
      )}
    </span>
  );
}
