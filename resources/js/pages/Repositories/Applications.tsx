import { Trans, useLingui } from '@lingui/react/macro';
import { type ReactNode, useState } from 'react';
import type { Key } from 'react-aria-components';

import { type MovedApplication, RecentlyMoved } from '../../components/application/RecentlyMoved';
import { type ApplicationState, ApplicationStateBadge } from '../../components/ApplicationStateBadge';
import { Badge } from '../../components/Badge';
import type { Label } from '../../components/LabelBadge';
import { LabelLine } from '../../components/LabelLine';
import { Breadcrumb, Breadcrumbs, RepositoriesBreadcrumb } from '../../components/Breadcrumbs';
import { Link } from '../../components/Link';
import { type Paginated, Pagination } from '../../components/Pagination';
import { type RepositoryState, RepositoryStateBadge } from '../../components/RepositoryStateBadge';
import type { AggregateFillable } from '../../components/schema/types';
import { Section } from '../../components/Section';
import { ShortId } from '../../components/ShortId';
import { muted } from '../../components/styles';
import { Cell, Collection, Column, Row, Table, TableBody, TableHeader } from '../../components/Table';
import { cellText, type Lines, type TableItem, tableItems } from '../../components/views/lines';
import type { View } from '../../components/views/types';
import { ViewTabs } from '../../components/views/ViewTabs';
import { type ColumnChoice, ViewToolbar } from '../../components/views/ViewToolbar';
import { AppLayout } from '../../layouts/AppLayout';
import { useDates } from '../../useDates';

/** An application, with its lines: its own, which holds the fields outside any repetition, and those of its rows. */
interface Application extends Lines {
  /** What people name it by. */
  short_id: string;
  state: ApplicationState;
  submitted_at: string;
  /** The email address of the owner who submitted the application. */
  submitted_by: string;
  /** The name of the team the application was submitted to. */
  team: string;
  /** What reviewers marked the application with, in the order they put the labels on it. */
  labels: Label[];
}

interface Props {
  title: string;
  repository: {
    id: string;
    /** What people name it by. */
    short_id: string;
    name: string;
    description: string | null;
    state: RepositoryState;
  };
  organization: {
    id: string;
    name: string;
  };
  /** The applications submitted to the user's teams, the latest first, a page at a time. Drafts are left out. */
  applications: Paginated<Application>;
  /** Those the user moved to another team a moment ago, for as long as they can undo it, the last first. */
  moved: MovedApplication[];
  /**
   * What the form asks to be filled in, or asked earlier, which the table has a column for. An application that was
   * decided on keeps the form it was decided on, so what the form no longer asks for keeps its column.
   */
  columns: AggregateFillable[];
  /** The views the user keeps of the table, in the order they added them: there is always one. */
  views: View[];
  /**
   * The view being shown, and the columns it shows: `id`, `state`, `submitted_at`, `submitted_by`, `team` and `labels` for
   * what every application has, and `node:` followed by its id for what the form asks.
   */
  view: View & { columns: string[] };
  /** Whether the form was ever published, and so has a history to show. */
  has_history: boolean;
  /** Members of the repository's teams review its applications; members of its organization manage it. */
  can: {
    update: boolean;
  };
}

/** A column of the table: how wide it is, and what it holds of a line. */
interface TableColumn extends ColumnChoice {
  isRowHeader?: boolean;
  width?: number;
  minWidth?: number;
  cell: (item: TableItem<Application>) => ReactNode;
}

export default function Applications({
  title,
  repository,
  organization,
  applications,
  moved,
  columns,
  views,
  view,
  has_history,
  can,
}: Props) {
  const { t, i18n } = useLingui();
  const { id, name } = repository;
  const dates = useDates({ dateStyle: 'long', timeStyle: 'short' });

  const labels = new Map(columns.map((column) => [column.id, column.label]));
  const items = tableItems(applications.data);
  // The rows of the applications are folded under them at first.
  const [expanded, setExpanded] = useState<Set<Key>>(new Set());

  const fixedColumns: TableColumn[] = [
    {
      id: 'id',
      name: t({
        comment: 'Column of the applications table holding the identifier of each application',
        message: 'ID',
      }),
      // It names the rows, to assistive technology too.
      isAlwaysShown: true,
      isRowHeader: true,
      minWidth: 200,
      cell: ({ application, row }) =>
        row === null ? (
          <Link href={`/repositories/${id}/applications/${application.id}`} className="font-mono">
            {application.short_id}
          </Link>
        ) : (
          <RowName label={labels.get(row.repetition) ?? ''} id={row.id} />
        ),
    },
    {
      id: 'state',
      name: t({
        comment:
          'Column of the applications table holding how far each application is in its review, such as submitted or approved',
        message: 'State',
      }),
      width: 180,
      cell: ofApplication((application) => <ApplicationStateBadge state={application.state} />),
    },
    {
      id: 'submitted_at',
      name: t({
        comment: 'Column of the applications table holding the date and time each application was submitted',
        message: 'Submitted at',
      }),
      minWidth: 220,
      cell: ofApplication((application) => dates.format(new Date(application.submitted_at))),
    },
    {
      id: 'submitted_by',
      name: t({
        comment:
          'Column of the applications table holding the email address of the user who submitted each application',
        message: 'Submitted by',
      }),
      minWidth: 220,
      cell: ofApplication((application) => application.submitted_by),
    },
    {
      id: 'team',
      name: t({
        comment: 'Column of the applications table holding the name of the team each application was submitted to',
        message: 'Team',
      }),
      minWidth: 140,
      cell: ofApplication((application) => application.team),
    },
    {
      id: 'labels',
      name: t({
        comment: 'Column of the applications table holding the labels reviewers marked each application with',
        message: 'Labels',
      }),
      minWidth: 200,
      cell: ofApplication((application) => <LabelLine labels={application.labels} />),
    },
  ];

  const formColumns: TableColumn[] = columns.map((column) => ({
    id: `node:${column.id}`,
    name: column.label,
    label: <FillableHeading column={column} />,
    minWidth: column.removed ? 280 : 200,
    // A line holds the columns outside any repetition, or those of its row's.
    cell: ({ application, row }) => cellText(i18n, column, (row ?? application).values),
  }));

  const shownColumns = [...fixedColumns, ...formColumns].filter((column) => view.columns.includes(column.id));

  return (
    <AppLayout
      breadcrumbs={
        <Breadcrumbs>
          <RepositoriesBreadcrumb />
          <Breadcrumb isName>{name}</Breadcrumb>
        </Breadcrumbs>
      }
    >
      <div className="flex items-start justify-between gap-4">
        <div className="flex flex-col gap-2">
          <span className={`${muted} flex flex-wrap items-baseline gap-x-2`}>
            {organization.name}
            <ShortId id={repository.short_id} />
          </span>
          <h1 className="flex items-center gap-3 text-2xl font-heading">
            {title}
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
            <Link href={`/repositories/${id}`} variant="secondary">
              <Trans comment="Link on the page listing a repository's applications, to the page where the organisation's members change the repository; a verb">
                Manage
              </Trans>
            </Link>
          )}
        </div>
      </div>

      {moved.length > 0 && <RecentlyMoved repositoryId={id} applications={moved} />}

      <Section
        title={
          <Trans comment="Heading above the table of the applications, as for a job or a grant, that were submitted to a repository">
            Submitted applications
          </Trans>
        }
      >
        <ViewTabs repositoryId={id} views={views} current={view} />
        {/* What a view's dialogs were left on isn't the next view's. */}
        <ViewToolbar
          key={view.id}
          repositoryId={id}
          view={view}
          fixedColumns={fixedColumns}
          formColumns={formColumns}
          canDelete={views.length > 1}
        />
        <Table
          aria-label={t`Submitted applications`}
          treeColumn="id"
          expandedKeys={expanded}
          onExpandedChange={setExpanded}
        >
          <TableHeader columns={shownColumns}>
            {(column) => (
              <Column isRowHeader={column.isRowHeader} width={column.width} minWidth={column.minWidth}>
                {column.label ?? column.name}
              </Column>
            )}
          </TableHeader>
          <TableBody
            items={items}
            dependencies={[shownColumns]}
            renderEmptyState={() => t`No application has been submitted to your teams yet.`}
          >
            {function line(item: TableItem<Application>) {
              return (
                <Row>
                  <Collection items={shownColumns} dependencies={[item]}>
                    {(column) => <Cell>{column.cell(item)}</Cell>}
                  </Collection>
                  <Collection items={item.children} dependencies={[shownColumns]}>
                    {line}
                  </Collection>
                </Row>
              );
            }}
          </TableBody>
        </Table>
        <Pagination page={applications} />
      </Section>
    </AppLayout>
  );
}

/** What a column of the application holds, which the lines of its rows leave empty. */
function ofApplication(cell: (application: Application) => ReactNode) {
  return ({ application, row }: TableItem<Application>) => (row === null ? cell(application) : null);
}

/** What names the line of a row: the repetition it is of, and its id, which it keeps wherever it is moved. */
function RowName({ label, id }: { label: string; id: string }) {
  return (
    <span className="flex items-baseline gap-2">
      <span className="truncate">{label}</span>
      <span className={`font-mono ${muted}`}>{id}</span>
    </span>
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
