import { Plural, Trans, useLingui } from '@lingui/react/macro';
import type { ReactNode } from 'react';

import { Badge } from '../Badge';
import { List, ListItem } from '../List';
import { ConditionSummary } from './ConditionSummary';
import { type SetOptions, SetOptionsContext } from './conditionWording';
import { dateAsWritten } from './dates';
import { NodeBadges } from './NodeBadges';
import { familyOf, nodeTypes } from './nodeTypes';
import type { Bound, DescribedCondition, NodeChange, PropertyChange } from './types';
import { quantity, symbolOf, type Unit } from './units';

interface Props {
  changes: NodeChange[];
  /** What the options that the conditions among the changes name are called, for those an option set keeps. */
  setOptions: SetOptions;
}

/** What changed from one schema to another: the nodes that were added, removed, moved or given other properties. */
export function ChangeList({ changes, setOptions }: Props) {
  return (
    <SetOptionsContext.Provider value={setOptions}>
      <List>
        {changes.map((change) => (
          <ChangedNode key={change.id} node={change} />
        ))}
      </List>
    </SetOptionsContext.Provider>
  );
}

function ChangedNode({ node }: { node: NodeChange }) {
  const { t } = useLingui();
  const { icon: Icon, name } = nodeTypes[node.type];
  const typeName = t(name);
  const place = node.path.join(' › ');
  const properties = node.change === 'changed' ? node.properties : [];
  // What the bounds of a number are counted in: the unit it has, and the one it had when that changed too.
  const unit = node.unit ?? null;
  const units = { before: unit, after: unit };
  for (const property of properties) if (property.property === 'unit') units.before = property.before;

  return (
    <ListItem nowrap>
      <div className="flex min-w-0 items-start gap-3">
        <Icon className="mt-0.5 size-4 shrink-0 text-fg-muted" />
        <div className="flex min-w-0 flex-col gap-1">
          {/* A label takes up to 200 characters, and so does each section an element is in: both are cut to a line. */}
          <span className="truncate text-xs text-fg-subtle" title={place || undefined}>
            {place ? (
              <Trans comment="Above an element in the list of the changes made to a form; {typeName} is its type, such as Text or Section, and {place} the sections it is in, from the outermost one">
                {typeName} in {place}
              </Trans>
            ) : (
              typeName
            )}
          </span>
          <span className="flex flex-wrap items-center gap-x-2 gap-y-1">
            <span
              className={`max-w-full truncate font-medium ${node.change === 'removed' ? 'line-through' : ''}`}
              title={node.label}
            >
              {node.label}
            </span>
            <NodeBadges node={node} />
          </span>
          {/* What changed of the condition of a node that was there is among its properties. */}
          {node.change === 'added' && node.condition && (
            <ConditionSummary
              condition={node.condition}
              lookup={(id) => node.condition_sources?.find((source) => source.id === id)}
            />
          )}
          {properties.length > 0 && (
            <ul className="flex flex-col gap-0.5 text-sm text-fg-muted">
              {properties.map((property) => (
                <li key={keyOf(property)} className="flex flex-col items-start wrap-anywhere">
                  <ChangedProperty change={property} units={units} />
                </li>
              ))}
            </ul>
          )}
        </div>
      </div>
      <span className="flex shrink-0 flex-col items-end gap-1 sm:flex-row sm:items-center sm:gap-2">
        {node.change === 'added' && (
          <Badge tone="success">
            <Trans comment="Marks an element of a form that the changes being published add to it">Added</Trans>
          </Badge>
        )}
        {node.change === 'removed' && (
          <Badge tone="danger">
            <Trans comment="Marks an element of a form that the changes being published remove from it">Removed</Trans>
          </Badge>
        )}
        {node.change === 'changed' && node.moved && (
          <Badge tone="info">
            <Trans comment="Marks an element of a form that the changes being published put elsewhere in the form">
              Moved
            </Trans>
          </Badge>
        )}
        {properties.length > 0 && (
          <Badge tone="info">
            <Trans comment="Marks an element of a form whose properties, listed under it, the changes being published alter">
              Changed
            </Trans>
          </Badge>
        )}
      </span>
    </ListItem>
  );
}

/** Tells the changes to a node apart: a property changes once, except for the options of a choice and what they fill in. */
function keyOf(change: PropertyChange): string {
  if ('id' in change) return `${change.property}:${change.id}`;
  if ('label' in change) return `${change.property}:${change.label}`;
  if (change.property === 'option_label') return `${change.property}:${change.before}`;
  if (change.property === 'other_options') return `${change.property}:${change.change}`;

  return change.property;
}

function ChangedProperty({
  change,
  units,
}: {
  change: PropertyChange;
  units: Record<'before' | 'after', Unit | null>;
}) {
  const { t, i18n } = useLingui();
  const none = t({
    comment:
      'Stands for a value that is not set, in a change to an element of a form such as "Maximum: none → 10": a limit or a unit that is not set, or an option without a value',
    message: 'none',
  });
  const number = (value: number | null) => (value === null ? none : i18n.number(value));
  const bound = (value: Bound | null, unit: Unit | null) => {
    if (value === null) return none;

    return typeof value === 'string' ? dateAsWritten(i18n, value) : quantity(i18n, value, unit);
  };
  const isDate = 'before' in change && (typeof change.before === 'string' || typeof change.after === 'string');

  switch (change.property) {
    case 'label': {
      const { before, after } = change;

      return (
        <Trans comment="A change to an element of a form: {before} is the label it had, {after} the one it has now">
          Label: {before} → {after}
        </Trans>
      );
    }
    case 'description':
      if (change.before === null) {
        return <Trans comment="A change to an element of a form: it was given a description">Description added</Trans>;
      }
      if (change.after === null) {
        return <Trans comment="A change to an element of a form: it lost its description">Description removed</Trans>;
      }

      return (
        <Trans comment="A change to an element of a form: its description was reworded">Description changed</Trans>
      );
    case 'audience':
      return change.after === 'reviewers' ? (
        <Trans comment="A change to an element of a form: applicants no longer see it">
          Now for the reviewers only
        </Trans>
      ) : (
        <Trans comment="A change to an element of a form: applicants see it too from now on">Now for everyone</Trans>
      );
    case 'type': {
      const variant = familyOf(change.before.type)?.variant;

      // Within a family, the type follows a setting, which is what was changed.
      if (variant && familyOf(change.after.type)?.variant === variant) {
        return t(change.after.type === variant.type ? variant.turnedOn : variant.turnedOff);
      }

      const before = t(nodeTypes[change.before.type].name);
      const after = t(nodeTypes[change.after.type].name);

      return (
        <Trans comment="A change to an element of a form: {before} is the type it had, such as Text, {after} the one it has now">
          Type: {before} → {after}
        </Trans>
      );
    }
    case 'read_only':
      return change.after ? (
        <Trans comment="A change to a field of a form: only the option picked in another field fills it in from now on">
          Now read-only
        </Trans>
      ) : (
        <Trans comment="A change to a field of a form: applicants fill it in from now on">No longer read-only</Trans>
      );
    case 'required':
      return change.after ? (
        <Trans comment="A change to a field of a form: applicants have to fill it in from now on">Now required</Trans>
      ) : (
        <Trans comment="A change to a field of a form: applicants may leave it empty from now on">
          No longer required
        </Trans>
      );
    case 'max_length': {
      const before = number(change.before);
      const after = number(change.after);

      return (
        <Trans comment="A change to a text field of a form: how many characters it took at most, and takes now">
          Maximum length: {before} → {after}
        </Trans>
      );
    }
    case 'unit': {
      const before = change.before ? symbolOf(i18n, change.before) : none;
      const after = change.after ? symbolOf(i18n, change.after) : none;

      return (
        <Trans comment="A change to a number field of a form: {before} is what its answers were counted in, such as cm or hours, and {after} what they are counted in now">
          Unit: {before} → {after}
        </Trans>
      );
    }
    case 'min': {
      const before = bound(change.before, units.before);
      const after = bound(change.after, units.after);

      return isDate ? (
        <Trans comment="A change to a date field of a form: the earliest date it took, and takes now">
          Earliest: {before} → {after}
        </Trans>
      ) : (
        <Trans comment="A change to a number field of a form: the smallest number it took, and takes now">
          Minimum: {before} → {after}
        </Trans>
      );
    }
    case 'max': {
      const before = bound(change.before, units.before);
      const after = bound(change.after, units.after);

      return isDate ? (
        <Trans comment="A change to a date field of a form: the latest date it took, and takes now">
          Latest: {before} → {after}
        </Trans>
      ) : (
        <Trans comment="A change to a number field of a form: the largest number it took, and takes now">
          Maximum: {before} → {after}
        </Trans>
      );
    }
    case 'past':
      return change.after ? (
        <Trans comment="A change to a date field of a form: it only takes dates in the past from now on">
          Now has to be in the past
        </Trans>
      ) : (
        <Trans comment="A change to a date field of a form: it takes dates in the future too from now on">
          No longer has to be in the past
        </Trans>
      );
    case 'positive':
      return change.after ? (
        <Trans comment="A change to a number field of a form: it no longer takes negative numbers, but still takes zero">
          Now has to be positive or zero
        </Trans>
      ) : (
        <Trans comment="A change to a number field of a form: it takes negative numbers too from now on">
          No longer has to be positive or zero
        </Trans>
      );
    case 'level':
      return change.after === 'warning' ? (
        <Trans comment="A change to a notice of a form: it warns rather than explains from now on">Now a warning</Trans>
      ) : (
        <Trans comment="A change to a notice of a form: it explains rather than warns from now on">
          No longer a warning
        </Trans>
      );
    case 'option_added': {
      const { label } = change;

      return (
        <Trans comment="A change to a choice field of a form; {label} is the new option">Option added: {label}</Trans>
      );
    }
    case 'option_removed': {
      const { label } = change;

      return (
        <Trans comment="A change to a choice field of a form; {label} is the option it no longer has">
          Option removed: {label}
        </Trans>
      );
    }
    case 'option_label': {
      const { before, after } = change;

      return (
        <Trans comment="A change to a choice field of a form: {before} is the label one of its options had, {after} the one it has now">
          Option renamed: {before} → {after}
        </Trans>
      );
    }
    case 'option_value': {
      const { label } = change;
      const before = change.before ?? none;
      const after = change.after ?? none;

      return (
        <Trans comment="A change to a choice field of a form: {label} is one of its options, {before} what its answers were known by outside the form, such as a code, and {after} what they are known by now">
          Value of the option {label}: {before} → {after}
        </Trans>
      );
    }
    case 'options_reordered':
      return (
        <Trans comment="A change to a choice field of a form: its options are listed in another order">
          Options reordered
        </Trans>
      );
    case 'other_options':
      return <OtherOptions change={change.change} count={change.count} />;
    case 'options_source':
      return (
        <Trans comment="A change to a choice field of a form: its options no longer come from the same list">
          Options taken from another list
        </Trans>
      );
    case 'filled': {
      const { label, header } = change;

      return header === null ? (
        <Trans comment="A change to a choice field of a form: picking one of its options fills in another field from now on, which is called {label}">
          Now fills in {label}
        </Trans>
      ) : (
        <Trans comment="A change to a choice field of a form: picking one of its options fills in another field from now on, which is called {label}; {header} is the column of the imported file it is filled in from">
          Now fills in {label}, from the column “{header}”
        </Trans>
      );
    }
    case 'unfilled': {
      const { label } = change;

      return (
        <Trans comment="A change to a choice field of a form: picking one of its options no longer fills in another field, which is called {label}">
          No longer fills in {label}
        </Trans>
      );
    }
    case 'option_fills': {
      const { label } = change;

      return (
        <Trans comment="A change to a choice field of a form: picking {label}, one of its options, fills in other fields with something else than before">
          Option that fills in something else: {label}
        </Trans>
      );
    }
    case 'condition': {
      const { before, after } = change;

      if (before === null) {
        return (
          <Described
            condition={after}
            lead={
              <Trans comment="A change to an element of a form, which is no longer always shown; ahead of the first of the rules it is shown under from now on, as in “Now only shown when Age is at least 18”">
                Now only shown when
              </Trans>
            }
          />
        );
      }
      if (after === null) {
        return (
          <Described
            condition={before}
            lead={
              <Trans comment="A change to an element of a form, which is always shown from now on; ahead of the first of the rules it was shown under, as in “No longer only shown when Age is at least 18”">
                No longer only shown when
              </Trans>
            }
          />
        );
      }

      return (
        <>
          <Described
            condition={before}
            lead={
              <Trans comment="A change to an element of a form, whose condition is another one; ahead of the first of the rules it was shown under, as in “Was shown when Age is at least 18”, with the rules it is shown under now right below">
                Was shown when
              </Trans>
            }
          />
          <Described
            condition={after}
            lead={
              <Trans comment="A change to an element of a form, whose condition is another one; ahead of the first of the rules it is shown under from now on, as in “Now shown when Age is at least 21”, with the rules it was shown under right above">
                Now shown when
              </Trans>
            }
          />
        </>
      );
    }
  }
}

type OtherOptionsChange = Extract<PropertyChange, { property: 'other_options' }>;

/** How many more options of a choice changed in a way than the changes tell one by one. */
function OtherOptions({ change, count }: Pick<OtherOptionsChange, 'change' | 'count'>) {
  switch (change) {
    case 'added':
      return (
        <Plural
          value={count}
          one="# other option added"
          other="# other options added"
          comment="A change to a choice field of a form that has many options: after the first options that were added, how many more were"
        />
      );
    case 'removed':
      return (
        <Plural
          value={count}
          one="# other option removed"
          other="# other options removed"
          comment="A change to a choice field of a form that has many options: after the first options that were removed, how many more were"
        />
      );
    case 'renamed':
      return (
        <Plural
          value={count}
          one="# other option renamed"
          other="# other options renamed"
          comment="A change to a choice field of a form that has many options: after the first options that were given another label, how many more were"
        />
      );
    case 'revalued':
      return (
        <Plural
          value={count}
          one="# other option given another value"
          other="# other options given another value"
          comment="A change to a choice field of a form that has many options: after the first options whose value changed, what they are known by outside the form, how many more had theirs changed"
        />
      );
    case 'refilled':
      return (
        <Plural
          value={count}
          one="# other option that fills in something else"
          other="# other options that fill in something else"
          comment="A change to a choice field of a form that has many options: after the first options that fill in other fields with something else than before, how many more do"
        />
      );
  }
}

/** A condition as it reads, with the fields it looks at as the schema it is from has them. */
function Described({ condition, lead }: { condition: DescribedCondition | null; lead: ReactNode }) {
  if (condition === null) return null;

  const { sources } = condition;

  return (
    <ConditionSummary
      condition={condition.condition}
      lookup={(id) => sources.find((source) => source.id === id)}
      lead={lead}
    />
  );
}
