import { Trans, useLingui } from '@lingui/react/macro';

import { Select, type SelectOption, type SelectSection } from '../Select';
import { Switch } from '../Switch';
import { allows, boundsOf, type DrawerTarget, type NodeFormData, ratioOf } from './nodeForm';
import { familyOf, fieldFamilies } from './nodeTypes';
import { PropertyGroup } from './PropertyGroup';
import { hasOptions, isText, type NodeType } from './types';
import { dimensions, nameOf, type Unit, type UnitRatio } from './units';

interface Props {
  data: NodeFormData;
  target: DrawerTarget;
  /** The units a number can be counted in. */
  units: UnitRatio[];
  onRetype: (kind: NodeType) => void;
  onUnitChange: (unit: Unit | null) => void;
}

/** The kind of answer a field takes: its type, its family's setting and its unit. Nothing when there is no choice. */
export function AnswerSettings({ data, target, units, onRetype, onUnitChange }: Props) {
  const { t, i18n } = useLingui();
  const type = data.kind;
  // The type the node has in the schema, and the one it was published with.
  const saved = target.mode === 'edit' ? target.node.type : null;
  const published = target.mode === 'edit' ? target.published : null;
  // Only what applicants fill in has a family, as opposed to what holds or explains other nodes.
  const family = familyOf(type);
  // A field that was never published takes any family.
  const families =
    saved && !published ? fieldFamilies.filter((option) => option === family || allows(target, option.base)) : [];
  // One that was only becomes text, and comes back from it until that is published: to the type it is back to.
  const beforeText =
    published && saved && !isText(published) && allows(target, 'text') ? (isText(saved) ? published : saved) : null;
  // Whether there is anything to say of the kind of answer the field takes: another type, or its family's setting.
  const hasTypeSettings = families.length > 1 || beforeText !== null || family?.variant !== undefined;

  if (!hasTypeSettings) return null;

  // A number that was published with a unit keeps one of its dimension, which the answers it was given convert to.
  const publishedUnit = target.mode === 'edit' ? target.publishedUnit : null;
  const keptDimension = ratioOf(units, publishedUnit)?.dimension;
  const unitOptions = keptDimension
    ? units.filter(({ dimension }) => dimension === keptDimension).map(({ unit }) => unitOption(unit))
    : [
        {
          id: 'none',
          name: t({
            comment: 'First option of the list of units of a number field of a form: the number is counted in nothing',
            message: 'No unit',
          }),
        },
        ...unitSections(),
      ];

  function unitOption(unit: Unit): SelectOption {
    return { id: unit, name: nameOf(i18n, unit) };
  }

  /** The units, each dimension's under its heading. */
  function unitSections(): SelectSection[] {
    const sections: SelectSection[] = [];

    for (const { unit, dimension } of units) {
      const id = `dimension:${dimension}`;
      if (sections.at(-1)?.id !== id) sections.push({ id, title: t(dimensions[dimension]), options: [] });

      sections.at(-1)?.options.push(unitOption(unit));
    }

    return sections;
  }

  const optionsLost = saved && hasOptions(saved) && !hasOptions(type) && (
    <Trans comment="Under the type of a choice field of a form, once another type is picked for it">
      Its options will be removed.
    </Trans>
  );

  return (
    <PropertyGroup
      title={
        <Trans comment="Heading in the properties of a field of a form, above the settings for the kind of answer it takes, such as a number with or without decimals">
          Answer
        </Trans>
      }
    >
      {family && families.length > 1 && (
        <Select
          name="kind"
          label={t({ comment: 'Label of the field for the type of an element of a form', message: 'Type' })}
          selectedKey={family.base}
          onSelectionChange={(key) => {
            if (key !== family.base) onRetype(key as NodeType);
          }}
          options={families.map((option) => ({ id: option.base, name: t(option.name), icon: option.icon }))}
          description={optionsLost}
        />
      )}
      {beforeText && (
        <Switch
          isSelected={isText(type)}
          onChange={(isSelected) => onRetype(isSelected ? 'text' : beforeText)}
          description={
            <>
              <Trans comment="Under the switch that turns a field of a form that was already published, such as a number or a date, into a text field">
                The answers already given are kept as text. Once this is published, it stays a text field.
              </Trans>{' '}
              {optionsLost}
            </>
          }
        >
          <Trans comment="Switch in the properties of a field of a form that was already published, such as a number or a date: the field takes any text instead from now on">
            Turn it into a text field
          </Trans>
        </Switch>
      )}
      {family?.variant && (
        <Switch
          isSelected={type === family.variant.type}
          onChange={(isSelected) => onRetype(isSelected && family.variant ? family.variant.type : family.base)}
          isDisabled={!allows(target, type === family.base ? family.variant.type : family.base)}
          description={published === family.variant.type && type === family.base && t(family.variant.loss)}
        >
          {t(family.variant.setting)}
        </Switch>
      )}
      {boundsOf(type) === 'number' && (
        <Select
          name="unit"
          label={t({
            comment:
              'Label of the field for what the answers to a number field of a form are counted in, such as centimetres or hours',
            message: 'Unit',
          })}
          selectedKey={data.unit ?? 'none'}
          onSelectionChange={(key) => onUnitChange(key === 'none' ? null : (key as Unit))}
          options={unitOptions}
          isDisabled={keptDimension !== undefined && unitOptions.length === 1}
          description={
            keptDimension ? (
              unitOptions.length === 1 ? (
                <Trans comment="Under the unit of a number field of a form that was already published, when its unit, such as percent, converts to no other">
                  It was published with this unit, which converts to no other.
                </Trans>
              ) : (
                <Trans comment="Under the unit of a number field of a form that was already published with a unit, such as centimetres: it can only be given another unit of the same kind, such as metres">
                  It was published with a unit, so it only takes one the answers already given convert to.
                </Trans>
              )
            ) : (
              published &&
              data.unit && (
                <Trans comment="Under the unit of a number field of a form that was already published without a unit, once one is picked for it">
                  The answers already given will be counted in this unit, as they are.
                </Trans>
              )
            )
          }
        />
      )}
    </PropertyGroup>
  );
}
