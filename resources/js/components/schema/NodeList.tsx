import { Plural, Trans, useLingui } from '@lingui/react/macro';
import {
  ArrowDown,
  ArrowUp,
  BetweenHorizontalStart,
  ChevronDown,
  ChevronRight,
  Plus,
  SlidersHorizontal,
} from 'lucide-react';
import { memo, useEffect, useRef, useState } from 'react';
import { Disclosure, DisclosurePanel } from 'react-aria-components';

import { Badge } from '../Badge';
import { Button } from '../Button';
import { IconButton } from '../IconButton';
import { AddNodeMenu } from './AddNodeMenu';
import { ConditionSummary } from './ConditionSummary';
import { NodeBadges } from './NodeBadges';
import { nodeTypes } from './nodeTypes';
import { RemoveNodeDialog } from './RemoveNodeDialog';
import { useSchema, useSchemaEditor } from './SchemaEditorContext';
import { type Condition, count, holdsNodes, type Place, type SchemaNode, within } from './types';
import { symbolOf } from './units';

interface Props {
  nodes: SchemaNode[];
  /** The node that holds them, unless they are at the top of the schema. */
  parent: string | null;
  place: Place;
}

/** The cards of the nodes, followed by a button that adds one after them. */
export const NodeList = memo(function NodeList({ nodes, parent, place }: Props) {
  const { isFull } = useSchemaEditor();

  return (
    <div className="flex flex-col gap-3">
      {nodes.map((node, index) => (
        <NodeCard
          key={node.id}
          node={node}
          previous={nodes[index - 1]?.id ?? null}
          beforePrevious={nodes[index - 2]?.id ?? null}
          next={nodes[index + 1]?.id ?? null}
          parent={parent}
          place={place}
        />
      ))}
      <AddNodeMenu
        place={place}
        parent={parent}
        after={nodes.at(-1)?.id ?? null}
        trigger={
          <Button variant="secondary" className="gap-2 self-start" isDisabled={isFull}>
            <Plus className="size-4" />
            <Trans comment="Button under the elements of a form, or of one of its sections, that adds an element after them">
              Add element
            </Trans>
          </Button>
        }
      />
    </div>
  );
});

interface CardProps extends Omit<Props, 'nodes'> {
  node: SchemaNode;
  /** The ids of the nodes around it. */
  previous: string | null;
  beforePrevious: string | null;
  next: string | null;
}

/**
 * The card of a node. There can be hundreds, so it is only drawn again for a change to its node or to those right
 * around it: what depends on the rest of the schema is left to `ConditionToComplete` and `NodeCondition`.
 */
const NodeCard = memo(function NodeCard({ node, previous, beforePrevious, next, parent, place }: CardProps) {
  const { t, i18n } = useLingui();
  const { isFull, edit, move } = useSchemaEditor();

  const { label, type, audience } = node;
  const { icon: Icon, name } = nodeTypes[type];
  const isContainer = holdsNodes(node);
  const [isFolded, setFolded] = useState(false);
  const held = count(node.children);
  const isFirst = previous === null;
  const isLast = next === null;

  const up = useRef<HTMLButtonElement>(null);
  const down = useRef<HTMLButtonElement>(null);
  const wasMoved = useRef(false);

  // Once the node can go no further, the button that took it there is disabled and loses the focus: it goes to the
  // other one.
  useEffect(() => {
    if (!wasMoved.current) return;

    wasMoved.current = false;
    if (isFirst) down.current?.focus();
    else if (isLast) up.current?.focus();
  }, [previous, isFirst, isLast]);

  function moveAfter(sibling: string | null) {
    wasMoved.current = true;
    move(node, parent, sibling);
  }

  const card = (
    <>
      <div className="flex items-start gap-3">
        <Icon className="mt-0.5 size-4 shrink-0 text-fg-muted" />
        <div className="flex min-w-0 flex-1 flex-col gap-1">
          <span className="text-xs text-fg-subtle">
            {t(name)}
            {node.unit && ` · ${symbolOf(i18n, node.unit)}`}
          </span>
          <span className="flex flex-wrap items-center gap-2">
            <span className="font-medium wrap-anywhere">{label}</span>
            <NodeBadges node={node} />
            <ConditionToComplete node={node} />
            <ConditionNeverMet node={node} />
          </span>
          {node.description && (
            <p className="line-clamp-3 text-sm whitespace-pre-line text-fg-muted">{node.description}</p>
          )}
          {node.condition && <NodeCondition condition={node.condition} />}
          {isContainer && isFolded && (
            <span className="text-sm text-fg-subtle">
              <Plural
                value={held}
                _0="Empty"
                one="# element inside"
                other="# elements inside"
                comment="On a folded section of a form: how many elements the section holds"
              />
            </span>
          )}
        </div>
        {isContainer && (
          <IconButton
            slot="trigger"
            label={
              isFolded
                ? t({
                    comment:
                      'Accessible name of the button on a folded section of a form that shows what it holds; {label} is the section',
                    message: `Unfold ${label}`,
                  })
                : t({
                    comment:
                      'Accessible name of the button on a section of a form that hides what it holds; {label} is the section',
                    message: `Fold ${label}`,
                  })
            }
          >
            {isFolded ? <ChevronRight className="size-4" /> : <ChevronDown className="size-4" />}
          </IconButton>
        )}
      </div>

      {isContainer && (
        <DisclosurePanel className="ml-2 border-l border-line pl-4">
          <NodeList nodes={node.children} parent={node.id} place={within({ type, audience }, place)} />
        </DisclosurePanel>
      )}

      <div className="flex items-center justify-between gap-2 border-t border-line pt-2">
        <code className="text-xs text-fg-subtle">{node.id}</code>
        <div className="flex items-center gap-1">
          <AddNodeMenu
            place={place}
            parent={parent}
            after={previous}
            trigger={
              <IconButton
                isDisabled={isFull}
                label={t({
                  comment:
                    'Accessible name of the button on an element of a form that adds a new element right before it; {label} is the element',
                  message: `Add an element before ${label}`,
                })}
              >
                <BetweenHorizontalStart className="size-4" />
              </IconButton>
            }
          />
          <IconButton
            ref={up}
            isDisabled={isFirst}
            onPress={() => moveAfter(beforePrevious)}
            label={t({
              comment:
                'Accessible name of the button on an element of a form that moves it before the previous one; {label} is the element',
              message: `Move ${label} up`,
            })}
          >
            <ArrowUp className="size-4" />
          </IconButton>
          <IconButton
            ref={down}
            isDisabled={isLast}
            onPress={() => moveAfter(next)}
            label={t({
              comment:
                'Accessible name of the button on an element of a form that moves it after the next one; {label} is the element',
              message: `Move ${label} down`,
            })}
          >
            <ArrowDown className="size-4" />
          </IconButton>
          <RemoveNodeDialog node={node} />
          <IconButton
            onPress={() => edit(node, place)}
            label={t({
              comment:
                'Accessible name of the button on an element of a form that opens its properties; {label} is the element',
              message: `Properties of ${label}`,
            })}
          >
            <SlidersHorizontal className="size-4" />
          </IconButton>
        </div>
      </div>
    </>
  );

  // Only a node that holds others folds.
  return isContainer ? (
    <Disclosure
      isExpanded={!isFolded}
      onExpandedChange={(isExpanded) => setFolded(!isExpanded)}
      className={cardClassName}
    >
      {card}
    </Disclosure>
  ) : (
    <div className={cardClassName}>{card}</div>
  );
});

function ConditionToComplete({ node }: { node: SchemaNode }) {
  const { hasConditionToComplete } = useSchema();

  return (
    hasConditionToComplete(node) && (
      <Badge tone="warning">
        <Trans comment="Marks an element of a form whose condition lacks something, such as the field it looks at, which was removed">
          Condition to complete
        </Trans>
      </Badge>
    )
  );
}

function ConditionNeverMet({ node }: { node: SchemaNode }) {
  const issue = useSchema().neverMet(node);

  return (
    issue && (
      <Badge tone="danger">
        {issue.issue === 'never_shown' ? (
          <Trans comment="Marks an element of a form that is only shown under a condition that no answers meet, such as an age both above 65 and below 18">
            Never shown
          </Trans>
        ) : (
          <Trans comment="Marks an element of a form that is shown when any of several rules is met, one of which no answers meet, such as an age below zero">
            Rule never met
          </Trans>
        )}
      </Badge>
    )
  );
}

function NodeCondition({ condition }: { condition: Condition }) {
  const { byId } = useSchema();

  return <ConditionSummary condition={condition} lookup={(id) => byId.get(id)} />;
}

const cardClassName = 'flex flex-col gap-3 rounded-box border border-line bg-surface p-4';
