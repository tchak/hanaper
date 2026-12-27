import { router, usePage } from '@inertiajs/react';
import { Plural, Trans, useLingui } from '@lingui/react/macro';
import { Plus } from 'lucide-react';
import { useEffect, useMemo, useRef, useState } from 'react';

import { Breadcrumb, RepositoryBreadcrumbs } from '../../components/Breadcrumbs';
import { IconButton } from '../../components/IconButton';
import { Link } from '../../components/Link';
import type { RepositoryState } from '../../components/RepositoryStateBadge';
import type { OnSubmission } from '../../components/SubmissionForm';
import { NodeDrawer } from '../../components/schema/NodeDrawer';
import { type ConditionCatalogue, nodesById } from '../../components/schema/conditions';
import { type SetOptions, SetOptionsContext } from '../../components/schema/conditionWording';
import type { DrawerTarget } from '../../components/schema/nodeForm';
import type { OptionSetSummary } from '../../components/schema/optionImport';
import { createFolding } from '../../components/schema/folding';
import { FirstPageForm } from '../../components/schema/FirstPageForm';
import { NodeList } from '../../components/schema/NodeList';
import { sectionNumbers } from '../../components/schema/numbering';
import { PageHeader } from '../../components/schema/PageHeader';
import { pageHolding, pageToShow } from '../../components/schema/pages';
import {
  type MoveOptions,
  type Schema as EditedSchema,
  SchemaContext,
  type SchemaEditor,
  SchemaEditorContext,
} from '../../components/schema/SchemaEditorContext';
import {
  count,
  type Fill,
  type FillingOption,
  type NodeType,
  onPage,
  type Place,
  type SchemaIssue,
  type SchemaLimits,
  type SchemaNode,
  setKey,
} from '../../components/schema/types';
import { useRemovalFocus } from '../../components/schema/useRemovalFocus';
import type { Unit, UnitRatio } from '../../components/schema/units';
import { muted } from '../../components/styles';
import { Tab, TabList, TabPanel, Tabs } from '../../components/Tabs';
import { useKept } from '../../kept';
import { AppLayout } from '../../layouts/AppLayout';

interface Props {
  repository: {
    id: string;
    name: string;
    state: RepositoryState;
    on_submission: OnSubmission;
  };
  organization: {
    id: string;
    name: string;
  };
  /** The pages of the schema of the repository's draft revision. */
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
  published_options: Record<string, FillingOption[]>;
  /** The option set each choice was published with, as its `setKey`, by id, for those that left their options to one. */
  published_option_sets: Record<string, string>;
  /** What each choice was published filling in, by id, for those that did. */
  published_fills: Record<string, Fill[]>;
  /** How many options each option set of the form has, and the first of them, by the `setKey` of the set. */
  option_sets: Record<string, OptionSetSummary>;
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
type Opened = Extract<DrawerTarget, { mode: 'add' }> | { mode: 'edit'; node: SchemaNode; place: Place | null };

export default function Schema(props: Props) {
  // A change to a node is answered with the whole schema, of which only its card is then drawn again.
  const { repository, organization, nodes, units, has_history, limits, issues, conditions, ...rest } = useKept(props);
  const { t } = useLingui();
  const { id, name } = repository;
  const approvesOnSubmission = repository.on_submission === 'approve';
  const [opened, setOpened] = useState<Opened | null>(null);
  const isMoving = useRef(false);
  // Whether a change came too late, to a form that somebody else had changed: it is then loaded again.
  const [isOutdated, setOutdated] = useState(false);

  // It is told until something else is changed of the form, whatever changes it: loading it again changes nothing.
  useEffect(
    () =>
      router.on('before', ({ detail: { visit } }) => {
        if (visit.method !== 'get') setOutdated(false);
      }),
    [],
  );
  const followed = useRef<string | null>(null);
  const [folding] = useState(createFolding);
  const { url } = usePage();
  // A link to the page can name a node, which it then opens on the page of.
  const [shown, setShown] = useState<string | null>(() => pageHolding(nodes, nodeIn(url)) ?? nodes[0]?.id ?? null);
  const [known, setKnown] = useState(nodes);

  if (known !== nodes) {
    setKnown(nodes);
    // The drawer of a page that is added is still open when the answer comes.
    setShown(pageToShow(known, nodes, shown, opened?.mode === 'add' && opened.type === 'page'));
  }

  // A node that was sent to another page is followed there, where its card then takes the focus.
  useEffect(() => {
    const page = pageHolding(nodes, followed.current);

    if (page) setShown(page);
  }, [nodes]);

  // Once a page is removed, the focus goes to the tab of the one that is then shown, or to what names the first one.
  const pages = useRemovalFocus(
    nodes.map((page) => page.id),
    '[role=tab][aria-selected=true], input:not([type=hidden])',
  );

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

  // The pages that have a condition to see to, their own or that of what they hold, which may not be the one shown.
  const toCorrect = useMemo(
    () => new Set([...toComplete, ...neverMet.keys()].map((id) => pageHolding(nodes, id))),
    [nodes, toComplete, neverMet],
  );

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

  const editor = useMemo((): SchemaEditor => {
    // What was moved or removed, or where it went, may be gone. The page of the error would take the editor away.
    const refreshOutdated: SchemaEditor['onHttpException'] = ({ status }) => {
      if (status !== 404 && status !== 409) return;

      setOutdated(true);
      router.reload();

      return false;
    };

    return {
      repositoryId: id,
      limits,
      isFull,
      approvesOnSubmission,
      add: (type, place, parent, after) =>
        setOpened({ mode: 'add', type, parent, after, lock: place?.isForReviewers ? 'parent' : null }),
      edit: (node, place) => setOpened({ mode: 'edit', node, place }),
      followed,
      folding,
      onHttpException: refreshOutdated,
      move: (node, parent, after, { isFollowed = false, onFailure }: MoveOptions = {}) => {
        if (isMoving.current) return false;

        let hasMoved = false;

        isMoving.current = true;
        followed.current = isFollowed ? node.id : null;
        router.put(
          `/repositories/${id}/nodes/${node.id}/position`,
          { parent, after },
          {
            preserveScroll: true,
            onHttpException: refreshOutdated,
            onSuccess: () => {
              hasMoved = true;
            },
            // Not all that fails is an error of a field: a move can come too late, or never reach the server.
            onFinish: () => {
              isMoving.current = false;
              if (hasMoved) return;

              followed.current = null;
              onFailure?.();
            },
          },
        );

        return true;
      },
    };
  }, [id, limits, isFull, approvesOnSubmission, folding]);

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
      publishedFills: rest.published_fills[node.id] ?? [],
      optionSet: set ? (rest.option_sets[set] ?? { count: 0, first: [] }) : null,
      lock: place?.isForReviewers ? 'parent' : isKept ? 'published' : null,
    };
  }

  const target = opened?.mode === 'edit' ? targetOf(opened) : opened;

  return (
    <AppLayout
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
              {isOutdated && (
                <p role="alert" className="text-sm text-error">
                  <Trans comment="Above a form being built, when an element couldn't be moved or removed because somebody else had changed the form">
                    The form was changed meanwhile, so it was loaded again. Try again if you still need to.
                  </Trans>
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
            </div>

            <div ref={pages} className="max-w-3xl">
              {nodes.length === 0 ? (
                <FirstPageForm />
              ) : (
                <Tabs selectedKey={shown ?? undefined} onSelectionChange={(key) => setShown(String(key))}>
                  <TabList
                    label={t({
                      comment: 'Accessible name of the tabs that each show a page of a form where the form is built',
                      message: 'Pages',
                    })}
                    end={
                      <IconButton
                        isDisabled={isFull}
                        onPress={() => editor.add('page', null, null, nodes.at(-1)?.id ?? null)}
                        label={t({
                          comment:
                            'Accessible name of the button, after the tabs of the pages of a form, that adds a page',
                          message: 'Add a page',
                        })}
                      >
                        <Plus className="size-4" />
                      </IconButton>
                    }
                  >
                    {nodes.map((page) => (
                      <Tab key={page.id} id={page.id} isInvalid={toCorrect.has(page.id)}>
                        <span className="max-w-56 truncate">{page.label}</span>
                      </Tab>
                    ))}
                  </TabList>
                  {nodes.map((page, index) => (
                    <TabPanel key={page.id} id={page.id}>
                      <PageHeader pages={nodes} index={index} />
                      <NodeList nodes={page.children} parent={page.id} place={onPage} />
                    </TabPanel>
                  ))}
                </Tabs>
              )}
            </div>

            <NodeDrawer conditions={conditions} units={units} target={target} onClose={() => setOpened(null)} />
          </SchemaContext.Provider>
        </SchemaEditorContext.Provider>
      </SetOptionsContext.Provider>
    </AppLayout>
  );
}

/** The id of the node that the address of the page names, if any: `?node=jqbms`. */
function nodeIn(url: string): string | null {
  return new URLSearchParams(url.split('?')[1]).get('node');
}
