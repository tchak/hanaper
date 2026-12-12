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
import { Disclosure, DisclosurePanel } from 'react-aria-components';

import { Badge } from '../Badge';
import { Button } from '../Button';
import { IconButton } from '../IconButton';
import { AddNodeMenu } from './AddNodeMenu';
import { nodeTypes } from './nodeTypes';
import { RemoveNodeDialog } from './RemoveNodeDialog';
import { useSchemaEditor } from './SchemaEditorContext';
import { count, holdsNodes, type Place, type SchemaNode, within } from './types';

interface Props {
  nodes: SchemaNode[];
  /** The node that holds them, unless they are at the top of the schema. */
  parent: string | null;
  place: Place;
}

/** The cards of the nodes, followed by a button that adds one after them. */
export function NodeList({ nodes, parent, place }: Props) {
  const { isFull } = useSchemaEditor();

  return (
    <div className="flex flex-col gap-3">
      {nodes.map((node, index) => (
        <NodeCard key={node.id} node={node} siblings={nodes} index={index} parent={parent} place={place} />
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
}

interface CardProps extends Omit<Props, 'nodes'> {
  node: SchemaNode;
  siblings: SchemaNode[];
  index: number;
}

function NodeCard({ node, siblings, index, parent, place }: CardProps) {
  const { t } = useLingui();
  const { isBusy, isFull, isFolded, setFolded, edit, move } = useSchemaEditor();

  const { label } = node;
  const { icon: Icon, name } = nodeTypes[node.type];
  const isContainer = holdsNodes(node);
  const folded = isFolded(node);
  const held = count(node.children);

  const card = (
    <>
      <div className="flex items-start gap-3">
        <Icon className="mt-0.5 size-4 shrink-0 text-fg-muted" />
        <div className="flex min-w-0 flex-1 flex-col gap-1">
          <span className="text-xs text-fg-subtle">{t(name)}</span>
          <span className="flex flex-wrap items-center gap-2">
            <span className="font-medium wrap-anywhere">{label}</span>
            {node.required && (
              <Badge>
                <Trans comment="Marks a field of a form that applicants have to fill in">Required</Trans>
              </Badge>
            )}
            {node.audience === 'reviewers' && (
              <Badge tone="info">
                <Trans comment="Marks an element of a form that applicants don't see: only the reviewers of their application do">
                  Reviewers only
                </Trans>
              </Badge>
            )}
            {node.level === 'warning' && (
              <Badge tone="warning">
                <Trans comment="Marks a notice of a form that warns, rather than explains">Warning</Trans>
              </Badge>
            )}
          </span>
          {node.description && (
            <p className="line-clamp-3 text-sm whitespace-pre-line text-fg-muted">{node.description}</p>
          )}
          {isContainer && folded && (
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
              folded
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
            {folded ? <ChevronRight className="size-4" /> : <ChevronDown className="size-4" />}
          </IconButton>
        )}
      </div>

      {isContainer && (
        <DisclosurePanel className="ml-2 border-l border-line pl-4">
          <NodeList nodes={node.children} parent={node.id} place={within(node, place)} />
        </DisclosurePanel>
      )}

      <div className="flex items-center justify-between gap-2 border-t border-line pt-2">
        <code className="text-xs text-fg-subtle">{node.id}</code>
        <div className="flex items-center gap-1">
          <AddNodeMenu
            place={place}
            parent={parent}
            after={siblings[index - 1]?.id ?? null}
            trigger={
              <IconButton
                isDisabled={isBusy || isFull}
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
            isDisabled={isBusy || index === 0}
            onPress={() => move(node, parent, siblings[index - 2]?.id ?? null)}
            label={t({
              comment:
                'Accessible name of the button on an element of a form that moves it before the previous one; {label} is the element',
              message: `Move ${label} up`,
            })}
          >
            <ArrowUp className="size-4" />
          </IconButton>
          <IconButton
            isDisabled={isBusy || index === siblings.length - 1}
            onPress={() => move(node, parent, siblings[index + 1]?.id ?? null)}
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
            isDisabled={isBusy}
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
      isExpanded={!folded}
      onExpandedChange={(isExpanded) => setFolded(node, !isExpanded)}
      className={cardClassName}
    >
      {card}
    </Disclosure>
  ) : (
    <div className={cardClassName}>{card}</div>
  );
}

const cardClassName = 'flex flex-col gap-3 rounded-box border border-line bg-surface p-4';
