import { router } from '@inertiajs/react';
import { Plural, Trans, useLingui } from '@lingui/react/macro';
import { useMemo, useRef, useState } from 'react';

import { Breadcrumb, RepositoryBreadcrumbs } from '../../components/Breadcrumbs';
import { Link } from '../../components/Link';
import type { RepositoryState } from '../../components/RepositoryStateBadge';
import { NodeDrawer } from '../../components/schema/NodeDrawer';
import { type ConditionCatalogue, nodesById } from '../../components/schema/conditions';
import { type SetOptions, SetOptionsContext } from '../../components/schema/conditionWording';
import type { DrawerTarget } from '../../components/schema/nodeForm';
import type { OptionSetSummary } from '../../components/schema/optionImport';
import { NodeList } from '../../components/schema/NodeList';
import { sectionNumbers } from '../../components/schema/numbering';
import {
  type Schema as EditedSchema,
  SchemaContext,
  type SchemaEditor,
  SchemaEditorContext,
} from '../../components/schema/SchemaEditorContext';
import {
  type ChoiceOption,
  count,
  type NodeType,
  type Place,
  type SchemaIssue,
  type SchemaLimits,
  type SchemaNode,
  setKey,
  top,
} from '../../components/schema/types';
import type { Unit, UnitRatio } from '../../components/schema/units';
import { muted } from '../../components/styles';
import { useKept } from '../../kept';
import { AppLayout } from '../../layouts/AppLayout';

interface Props {
  repository: {
    id: string;
    name: string;
    state: RepositoryState;
  };
  organization: {
    id: string;
    name: string;
  };
  /** The schema of the repository's draft revision. */
  nodes: SchemaNode[];
  /** The ids of the nodes that were published for the reviewers only, which stay theirs. */
  kept_to_reviewers: string[];
  /** The other types each node can be given, by id, for those that can be given any. */
  retypes: Record<string, NodeType[]>;
  /** The type each node was published with, by id, for those that were. */
  published_types: Record<string, NodeType>;
  /** The unit each number was published with, by id, for those that were published with one. */
  published_units: Record<string, Unit>;
  /** The options each choice was published with, by id, for those that were. */
  published_options: Record<string, ChoiceOption[]>;
  /** The option set each choice was published with, as its `setKey`, by id, for those that left their options to one. */
  published_option_sets: Record<string, string>;
  /** How many options each option set of the form has, and the first of them, by the `setKey` of the set. */
  option_sets: Record<string, Omit<OptionSetSummary, 'id'>>;
  /** What the options the conditions name are called, for those an option set keeps. */
  set_options: SetOptions;
  /** The units a number can be counted in, each dimension's together. */
  units: UnitRatio[];
  /** Whether the form was ever published, and so has a history to show. */
  has_history: boolean;
  limits: SchemaLimits;
  /** What keeps the form from being published. */
  issues: SchemaIssue[];
  /** What a condition can be. */
  conditions: ConditionCatalogue;
}

/** What the drawer was opened on. */
type Opened = Extract<DrawerTarget, { mode: 'add' }> | { mode: 'edit'; node: SchemaNode; place: Place };

export default function Schema(props: Props) {
  // A change to a node is answered with the whole schema, of which only its card is then drawn again.
  const { repository, organization, nodes, units, has_history, limits, issues, conditions, ...rest } = useKept(props);
  const { t } = useLingui();
  const { id, name } = repository;
  const [opened, setOpened] = useState<Opened | null>(null);
  const isMoving = useRef(false);
  const followed = useRef<string | null>(null);
  const isFull = count(nodes) >= limits.nodes;
  const toComplete = useMemo(
    () => new Set(issues.flatMap((issue) => (issue.issue === 'incomplete_condition' ? [issue.id] : []))),
    [issues],
  );
  const conditionsToComplete = toComplete.size;
  const neverMet = useMemo(
    () =>
      new Map(
        issues.flatMap((issue) =>
          issue.issue === 'never_shown' || issue.issue === 'rules_never_hold' ? [[issue.id, issue] as const] : [],
        ),
      ),
    [issues],
  );
  const conditionsNeverMet = neverMet.size;

  const schema = useMemo(
    (): EditedSchema => ({
      nodes,
      byId: nodesById(nodes),
      numbers: sectionNumbers(nodes),
      hasConditionToComplete: (node) => toComplete.has(node.id),
      neverMet: (node) => neverMet.get(node.id),
    }),
    [nodes, toComplete, neverMet],
  );

  const editor = useMemo(
    (): SchemaEditor => ({
      repositoryId: id,
      limits,
      isFull,
      add: (type, place, parent, after) =>
        setOpened({ mode: 'add', type, parent, after, lock: place.isForReviewers ? 'parent' : null }),
      edit: (node, place) => setOpened({ mode: 'edit', node, place }),
      followed,
      move: (node, parent, after, isFollowed = false) => {
        if (isMoving.current) return;

        isMoving.current = true;
        followed.current = isFollowed ? node.id : null;
        router.put(
          `/repositories/${id}/nodes/${node.id}/position`,
          { parent, after },
          {
            preserveScroll: true,
            onError: () => {
              followed.current = null;
            },
            onFinish: () => {
              isMoving.current = false;
            },
          },
        );
      },
    }),
    [id, limits, isFull],
  );

  function targetOf({ node, place }: Extract<Opened, { mode: 'edit' }>): DrawerTarget {
    const isKept = rest.kept_to_reviewers.includes(node.id);
    // A node that is no longer a choice goes back to the option set it was published with.
    const set = node.options
      ? node.options.source === 'option_set' && setKey(node.options)
      : rest.published_option_sets[node.id];

    return {
      mode: 'edit',
      node,
      retypes: rest.retypes[node.id] ?? [],
      published: rest.published_types[node.id] ?? null,
      publishedUnit: rest.published_units[node.id] ?? null,
      publishedOptions: rest.published_options[node.id] ?? [],
      optionSet: set ? { id: set, ...(rest.option_sets[set] ?? { count: 0, first: [] }) } : null,
      lock: place.isForReviewers ? 'parent' : isKept ? 'published' : null,
    };
  }

  const target = opened?.mode === 'edit' ? targetOf(opened) : opened;

  return (
    <AppLayout
      title={t({
        comment:
          "Browser tab title of the page where the form of a repository is built; {name} is the repository's name",
        message: `Form of ${name}`,
      })}
      breadcrumbs={
        <RepositoryBreadcrumbs organization={organization} repository={repository}>
          <Breadcrumb>
            <Trans comment="Breadcrumb of the page where the form applicants fill in for a repository is built">
              Form
            </Trans>
          </Breadcrumb>
        </RepositoryBreadcrumbs>
      }
    >
      <div className="flex flex-col gap-2">
        <div className="flex max-w-3xl flex-wrap items-baseline justify-between gap-x-4 gap-y-1">
          <h1 className="text-2xl font-heading">
            <Trans comment="Title of the page where the form applicants fill in for a repository is built">Form</Trans>
          </h1>
          {has_history && (
            <Link href={`/repositories/${id}/revisions`} className="text-sm">
              <Trans comment="Link from the page where a form is built to the list of what each of its publications changed of it">
                History
              </Trans>
            </Link>
          )}
        </div>
        <p className={muted}>
          {repository.state === 'draft' ? (
            <Trans comment="{name} is the repository's name">
              What applicants to {name} are asked to fill in, once it is published.
            </Trans>
          ) : (
            <Trans comment="{name} is the repository's name">
              The changes made here are kept as a draft: applicants to {name} still fill in the form that was published.
            </Trans>
          )}
        </p>
      </div>

      <SetOptionsContext.Provider value={rest.set_options}>
        <SchemaEditorContext.Provider value={editor}>
          <SchemaContext.Provider value={schema}>
            <div className="flex max-w-3xl flex-col gap-2">
              {nodes.length === 0 && (
                <p className={muted}>
                  <Trans>The form is empty. Add its first element.</Trans>
                </p>
              )}
              {isFull && (
                <p className={muted}>
                  <Plural
                    value={limits.nodes}
                    one="The form is full: it holds # element at most. Remove one to add another."
                    other="The form is full: it holds # elements at most. Remove one to add another."
                    comment="Shown above a form that has as many elements as a form can hold, where no more can be added"
                  />
                </p>
              )}
              {conditionsToComplete > 0 && (
                <p className="rounded-box border border-warning-line bg-warning-soft px-4 py-3 text-sm text-warning-soft-fg">
                  <Plural
                    value={conditionsToComplete}
                    one="# element has a condition to complete: the form can't be published until it is."
                    other="# elements have a condition to complete: the form can't be published until they are."
                    comment="Shown above a form some elements of which are shown under a condition that lacks something, such as the field it looks at, which was removed"
                  />
                </p>
              )}
              {conditionsNeverMet > 0 && (
                <p className="rounded-box border border-warning-line bg-warning-soft px-4 py-3 text-sm text-warning-soft-fg">
                  <Plural
                    value={conditionsNeverMet}
                    one="# element has a condition that can never be met: the form can't be published until it is corrected."
                    other="# elements have a condition that can never be met: the form can't be published until they are corrected."
                    comment="Shown above a form some elements of which are shown under a condition that no answers meet, or some rules of which none meet, such as an age both above 65 and below 18"
                  />
                </p>
              )}
              <NodeList nodes={nodes} parent={null} place={top} />
            </div>

            <NodeDrawer conditions={conditions} units={units} target={target} onClose={() => setOpened(null)} />
          </SchemaContext.Provider>
        </SchemaEditorContext.Provider>
      </SetOptionsContext.Provider>
    </AppLayout>
  );
}
