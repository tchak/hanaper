import { router } from '@inertiajs/react';
import { Plural, Trans, useLingui } from '@lingui/react/macro';
import { useRef, useState } from 'react';

import { Breadcrumb, RepositoryBreadcrumbs } from '../../components/Breadcrumbs';
import { Link } from '../../components/Link';
import type { RepositoryState } from '../../components/RepositoryStateBadge';
import { NodeDrawer } from '../../components/schema/NodeDrawer';
import { type ConditionCatalogue, nodesById } from '../../components/schema/conditions';
import type { DrawerTarget } from '../../components/schema/nodeForm';
import { NodeList } from '../../components/schema/NodeList';
import { type SchemaEditor, SchemaEditorContext } from '../../components/schema/SchemaEditorContext';
import {
  count,
  type NodeType,
  type SchemaIssue,
  type SchemaLimits,
  type SchemaNode,
  top,
} from '../../components/schema/types';
import type { Unit, UnitRatio } from '../../components/schema/units';
import { muted } from '../../components/styles';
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

export default function Schema({
  repository,
  organization,
  nodes,
  kept_to_reviewers,
  retypes,
  published_types,
  published_units,
  units,
  has_history,
  limits,
  issues,
  conditions,
}: Props) {
  const { t } = useLingui();
  const { id, name } = repository;
  const [target, setTarget] = useState<DrawerTarget | null>(null);
  const [folded, setFolded] = useState<ReadonlySet<string>>(new Set());
  const isMoving = useRef(false);
  const isFull = count(nodes) >= limits.nodes;
  const byId = nodesById(nodes);
  const toComplete = new Set(issues.flatMap((issue) => (issue.issue === 'incomplete_condition' ? [issue.id] : [])));
  const conditionsToComplete = toComplete.size;

  const editor: SchemaEditor = {
    repositoryId: id,
    nodes,
    nodeOf: (node) => byId.get(node),
    hasConditionToComplete: (node) => toComplete.has(node.id),
    limits,
    isFull,
    isFolded: (node) => folded.has(node.id),
    setFolded: (node, isFolded) => {
      const next = new Set(folded);

      if (isFolded) next.add(node.id);
      else next.delete(node.id);

      setFolded(next);
    },
    add: (type, place, parent, after) =>
      setTarget({ mode: 'add', type, parent, after, lock: place.isForReviewers ? 'parent' : null }),
    edit: (node, place) => {
      const isKept = kept_to_reviewers.includes(node.id);

      setTarget({
        mode: 'edit',
        node,
        retypes: retypes[node.id] ?? [],
        published: published_types[node.id] ?? null,
        publishedUnit: published_units[node.id] ?? null,
        lock: place.isForReviewers ? 'parent' : isKept ? 'published' : null,
      });
    },
    move: (node, parent, after) => {
      if (isMoving.current) return;

      isMoving.current = true;
      router.put(
        `/repositories/${id}/nodes/${node.id}/position`,
        { parent, after },
        {
          preserveScroll: true,
          onFinish: () => {
            isMoving.current = false;
          },
        },
      );
    },
  };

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

      <SchemaEditorContext.Provider value={editor}>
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
          <NodeList nodes={nodes} parent={null} place={top} />
        </div>
      </SchemaEditorContext.Provider>

      <NodeDrawer
        repositoryId={id}
        nodes={nodes}
        limits={limits}
        conditions={conditions}
        units={units}
        target={target}
        onClose={() => setTarget(null)}
      />
    </AppLayout>
  );
}
