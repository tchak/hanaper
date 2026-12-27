import { Plural, Trans } from '@lingui/react/macro';

import { Breadcrumb, RepositoryBreadcrumbs } from '../../components/Breadcrumbs';
import { Button } from '../../components/Button';
import { Form } from '../../components/Form';
import { Link } from '../../components/Link';
import { EmptyList } from '../../components/List';
import type { RepositoryState } from '../../components/RepositoryStateBadge';
import type { NamedTeam, RouteIssue } from '../../components/routing/types';
import { Section } from '../../components/Section';
import { ChangeList } from '../../components/schema/ChangeList';
import type { SetOptions } from '../../components/schema/conditionWording';
import type { NodeChange, SchemaIssue } from '../../components/schema/types';
import { muted } from '../../components/styles';
import { AppLayout } from '../../layouts/AppLayout';
import { toTheMinute, useDates } from '../../useDates';

interface Props {
  repository: {
    id: string;
    name: string;
    state: RepositoryState;
    /** When the repository closes on its own, if it does. */
    closes_at: string | null;
  };
  organization: {
    id: string;
    name: string;
  };
  /** What publishing changes of the form applicants fill in: from the published one, or from none, to the draft. */
  changes: NodeChange[];
  /** What the options that the conditions among the changes name are called, for those an option set keeps. */
  set_options: SetOptions;
  /** What the form lacks to be published. */
  issues: SchemaIssue[];
  /** Whether the repository's default team has a member, which it takes to publish it. */
  has_reviewers: boolean;
  /** What is wrong with the conditions that send applications to the teams, held to the form that is published. */
  routing_issues: ({ team: NamedTeam } & RouteIssue)[];
  /** The teams that such a condition sends applications to, with no member to review them. */
  teams_without_members: NamedTeam[];
  /** Whether the repository was to close by now, which it can't be published with. */
  closing_time_has_passed: boolean;
  /** How many applications were made to try a draft out, which publishing it deletes. */
  tests_count: number;
  /** Tells this publication from what it becomes once the repository or its form changes: sent back to confirm it. */
  version: string;
  can: {
    /** Whether nothing stands in the way: not the issues, nor a published form that hasn't changed. */
    publish: boolean;
  };
}

export default function Publication({
  repository,
  organization,
  changes,
  set_options,
  issues,
  has_reviewers,
  routing_issues,
  teams_without_members,
  closing_time_has_passed: hasClosingTimePassed,
  tests_count: testsCount,
  version,
  can,
}: Props) {
  const { id, name, state } = repository;
  const manage = `/repositories/${id}`;
  const form = `/repositories/${id}/schema`;
  const moments = useDates(toTheMinute);
  const isRefused =
    !has_reviewers ||
    hasClosingTimePassed ||
    issues.length > 0 ||
    routing_issues.length > 0 ||
    teams_without_members.length > 0;
  const closesOn = repository.closes_at && moments.format(new Date(repository.closes_at));

  return (
    <AppLayout
      breadcrumbs={
        <RepositoryBreadcrumbs organization={organization} repository={repository}>
          <Breadcrumb>
            {state === 'closed' ? (
              <Trans comment="Breadcrumb of the page where reopening a closed repository is confirmed">Reopen</Trans>
            ) : (
              <Trans comment="Breadcrumb of the page where publishing a repository, or the changes to its form, is confirmed">
                Publish
              </Trans>
            )}
          </Breadcrumb>
        </RepositoryBreadcrumbs>
      }
    >
      <div className="flex flex-col gap-2">
        <h1 className="text-2xl font-heading">
          {state === 'draft' && <Trans>Publish this repository?</Trans>}
          {state === 'published' && <Trans>Publish the changes to the form?</Trans>}
          {state === 'closed' && <Trans>Reopen this repository?</Trans>}
        </h1>
        <p className={`${muted} max-w-prose`}>
          {state === 'draft' && (
            <Trans comment="{name} is the repository's name">
              Once published, {name} can't go back to being a draft, and has to be closed before it can be deleted.
            </Trans>
          )}
          {state === 'published' && (
            <Trans comment="{name} is the repository's name">
              The applications started to {name} from now on, and those that still await a decision, will ask for the
              form as it is changed here. Those already decided on keep the form they were decided on.
            </Trans>
          )}
          {state === 'closed' && (
            <Trans comment="{name} is the repository's name">
              {name} will be published again, along with the changes made to its form since it was last published.
            </Trans>
          )}
        </p>
        {closesOn && !hasClosingTimePassed && (
          <p className={`${muted} max-w-prose`}>
            <Trans comment="Where the publication of a repository is confirmed; {name} is its name, {closesOn} a day and a time, with its time zone">
              {name} will close on {closesOn}.
            </Trans>
          </p>
        )}
      </div>

      {testsCount > 0 && (
        <p className="rounded-box border border-warning-line bg-warning-soft px-4 py-3 text-sm text-warning-soft-fg">
          <Plural
            value={testsCount}
            one="The application made to test this repository will be deleted when it is published."
            other="The # applications made to test this repository will be deleted when it is published."
            comment="Where the publication of a draft repository is confirmed"
          />
        </p>
      )}

      {isRefused && (
        <div className="flex flex-col gap-2 rounded-box border border-warning-line bg-warning-soft px-4 py-3 text-sm text-warning-soft-fg">
          <p>
            {state === 'closed' ? (
              <Trans>This repository can't be reopened yet:</Trans>
            ) : (
              <Trans>This repository can't be published yet:</Trans>
            )}
          </p>
          <ul className="flex list-disc flex-col gap-1 pl-5">
            {!has_reviewers && (
              <li>
                <Trans>
                  It needs a default team with at least one member to review its applications.{' '}
                  <Link href={`/repositories/${id}/teams`}>Choose its teams</Link>
                </Trans>
              </li>
            )}
            {teams_without_members.map((team) => (
              <li key={`members:${team.id}`}>
                <TeamWithoutMembers name={team.name} href={`/teams/${team.id}`} />
              </li>
            ))}
            {routing_issues.map(({ team, issue }) => (
              <li key={`routing:${team.id}`}>
                {issue === 'broken' ? (
                  <BrokenRouting name={team.name} href={`${manage}/teams/${team.id}/routing-rule/edit`} />
                ) : (
                  <RoutingNeverMet name={team.name} href={`${manage}/teams/${team.id}/routing-rule/edit`} />
                )}
              </li>
            ))}
            {hasClosingTimePassed && (
              <li>
                <Trans>
                  Its closing time has passed. <Link href={`${manage}/closing/edit`}>Change when it closes</Link>
                </Trans>
              </li>
            )}
            {issues.map((issue) =>
              issue.issue === 'no_fields' ? (
                <li key={issue.issue}>
                  <Trans>
                    Its form has no field to fill in. <Link href={form}>Build the form</Link>
                  </Trans>
                </li>
              ) : (
                <li key={`${issue.issue}:${issue.id}`}>
                  {issue.issue === 'empty_container' && (
                    <EmptyContainer label={issue.label} form={`${form}?node=${issue.id}`} />
                  )}
                  {issue.issue === 'incomplete_condition' && (
                    <IncompleteCondition label={issue.label} form={`${form}?node=${issue.id}`} />
                  )}
                  {issue.issue === 'never_filled' && (
                    <NeverFilled label={issue.label} form={`${form}?node=${issue.id}`} />
                  )}
                  {issue.issue === 'never_shown' && (
                    <NeverShown label={issue.label} form={`${form}?node=${issue.id}`} />
                  )}
                  {issue.issue === 'rules_never_hold' && (
                    <RulesNeverMet label={issue.label} form={`${form}?node=${issue.id}`} />
                  )}
                </li>
              ),
            )}
          </ul>
        </div>
      )}

      <Section
        title={
          <Trans comment="Heading above the list of what publishing a repository changes of the form applicants fill in">
            Changes to the form
          </Trans>
        }
        action={
          <Link href={form} className="text-sm">
            <Trans comment="Link from the page where a publication is confirmed to the page where the form of the repository is built">
              Edit the form
            </Trans>
          </Link>
        }
      >
        {changes.length > 0 ? (
          <ChangeList changes={changes} setOptions={set_options} />
        ) : (
          <EmptyList>
            {state === 'draft' ? (
              <Trans>The form is empty.</Trans>
            ) : state === 'published' ? (
              <Trans>The form hasn't changed since it was last published: there is nothing to publish.</Trans>
            ) : (
              <Trans>The form hasn't changed since it was last published.</Trans>
            )}
          </EmptyList>
        )}
      </Section>

      <Form
        action={`${manage}/publication?version=${version}`}
        method="post"
        className="flex flex-wrap items-center gap-3"
      >
        {({ processing, errors }) => (
          <>
            {errors.version && (
              <p role="alert" className="basis-full text-sm text-error">
                {errors.version}
              </p>
            )}
            <Button type="submit" isDisabled={!can.publish} isPending={processing}>
              {state === 'draft' && (
                <Trans comment="Button that confirms a draft repository should be published">Publish repository</Trans>
              )}
              {state === 'published' && (
                <Trans comment="Button that confirms the changes made to the form of a published repository should be published">
                  Publish changes
                </Trans>
              )}
              {state === 'closed' && (
                <Trans comment="Button that confirms a closed repository should be published again">
                  Reopen repository
                </Trans>
              )}
            </Button>
            <Link href={manage} variant="secondary">
              <Trans comment="Link that leaves the page where a publication is confirmed without publishing anything">
                Cancel
              </Trans>
            </Link>
          </>
        )}
      </Form>
    </AppLayout>
  );
}

function TeamWithoutMembers({ name, href }: { name: string; href: string }) {
  return (
    <Trans comment="Why a repository can't be published; {name} is a team that some applications are sent to by their answers">
      Applications are sent to the {name} team, which has no member to review them. <Link href={href}>Add one</Link>
    </Trans>
  );
}

function BrokenRouting({ name, href }: { name: string; href: string }) {
  return (
    <Trans comment="Why a form can't be published; {name} is a team that applications are sent to when they meet a condition, which looks at a field or an option that the form being published no longer has">
      The condition that sends applications to the {name} team doesn't fit this form: change it, or remove it.{' '}
      <Link href={href}>Edit the condition</Link>
    </Trans>
  );
}

function RoutingNeverMet({ name, href }: { name: string; href: string }) {
  return (
    <Trans comment="Why a form can't be published; {name} is a team that applications are sent to when they meet a condition, some rules of which no answers to the form meet">
      With this form, the condition that sends applications to the {name} team can't be met, or not by all of its rules:
      change it, or remove it. <Link href={href}>Edit the condition</Link>
    </Trans>
  );
}

function IncompleteCondition({ label, form }: { label: string; form: string }) {
  return (
    <Trans comment="Why a form can't be published; {label} is one of its elements, which is only shown when a condition holds">
      The condition of {label} is not complete: complete it, or remove it. <Link href={form}>Edit the form</Link>
    </Trans>
  );
}

function NeverFilled({ label, form }: { label: string; form: string }) {
  return (
    <Trans comment="Why a form can't be published; {label} is one of its fields, which applicants can't fill in themselves">
      {label} is read-only, and no choice fills it in: have the options of one fill it in, or let applicants do so.{' '}
      <Link href={form}>Edit the form</Link>
    </Trans>
  );
}

function NeverShown({ label, form }: { label: string; form: string }) {
  return (
    <Trans comment="Why a form can't be published; {label} is one of its elements, which is only shown under a condition that no answers meet, such as an age both above 65 and below 18">
      {label} is never shown, as its condition can never be met: correct it, or remove it.{' '}
      <Link href={form}>Edit the form</Link>
    </Trans>
  );
}

function RulesNeverMet({ label, form }: { label: string; form: string }) {
  return (
    <Trans comment="Why a form can't be published; {label} is one of its elements, which is shown when any of several rules is met, some of which no answers meet, such as an age below zero">
      Some rules of the condition of {label} can never be met: correct them, or remove them.{' '}
      <Link href={form}>Edit the form</Link>
    </Trans>
  );
}

function EmptyContainer({ label, form }: { label: string; form: string }) {
  return (
    <Trans comment="Why a form can't be published; {label} is one of its pages or sections, or a block applicants fill in several times">
      {label} is empty: add an element to it, or remove it. <Link href={form}>Edit the form</Link>
    </Trans>
  );
}
