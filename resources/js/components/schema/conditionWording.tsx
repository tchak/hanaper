import { Trans, useLingui } from '@lingui/react/macro';
import { createContext, type ReactNode, useContext } from 'react';

import { rulesOf, sourceOf } from './conditions';
import { dateAsWritten } from './dates';
import {
  type Condition,
  type ConditionRule,
  type ConditionSource,
  type ConditionValue,
  type NodeType,
  type Operator,
  setKey,
} from './types';
import { quantity } from './units';

/** The field a rule looks at, by its id. None for one the schema no longer has. */
export type SourceLookup = (id: string) => Omit<ConditionSource, 'id'> | undefined;

/**
 * What the options that the conditions name are called, for those an option set keeps: by the id of the set, then by
 * that of the option. A page is told as much with the conditions it shows.
 */
export type SetOptions = Record<string, Record<string, string>>;

export const SetOptionsContext = createContext<SetOptions>({});

const none: Record<string, string> = {};

/** What the options of the set that conditions name are called, by their ids. The set goes by its `setKey`. */
export function useSetOptions(setId: string): Record<string, string> {
  return useContext(SetOptionsContext)[setId] ?? none;
}

/** Stands for what a rule in the making lacks: its field, its operator or its value. */
const hole = '…';

/** The label of the field a rule looks at, set apart from the words around it. */
function Field({ children }: { children: ReactNode }) {
  return <span className="font-medium text-fg">{children}</span>;
}

/** What a rule compares an answer to, set apart from the words around it too, though less than the field. */
function Value({ children }: { children: ReactNode }) {
  return <span className="text-fg">{children}</span>;
}

/** The options a rule compares an answer to, any of which it may be: `France, Belgium or Spain`. */
function Options({ items }: { items: string[] }) {
  const { i18n } = useLingui();

  if (items.length === 0) return hole;

  return new Intl.ListFormat(i18n.locale, { style: 'long', type: 'disjunction' })
    .formatToParts(items)
    .map((part, index) => (part.type === 'element' ? <Value key={index}>{part.value}</Value> : part.value));
}

function isDate(type: NodeType | undefined): boolean {
  return type === 'date' || type === 'datetime';
}

/** How conditions read: rule by rule, where they are shown, and operator by operator, where they are edited. */
export function useConditionWording() {
  const { t, i18n } = useLingui();
  const setOptions = useContext(SetOptionsContext);

  /** What an operator is picked as, for a field of the type: a date comes before another, a number is less. */
  function operatorName(operator: Operator, type: NodeType): string {
    switch (operator) {
      case '=':
        return t({
          comment:
            'Operator of a rule that shows an element of a form, between a field and a value: Country "is" France',
          message: 'is',
        });
      case '!=':
        return t({
          comment:
            'Operator of a rule that shows an element of a form, between a field and a value: Country "is not" France',
          message: 'is not',
        });
      case '<':
        return isDate(type)
          ? t({
              comment:
                'Operator of a rule that shows an element of a form, between a date field and a date: Arrival "is before" 10 May 2024',
              message: 'is before',
            })
          : t({
              comment:
                'Operator of a rule that shows an element of a form, between a number field and a number: Age "is less than" 18',
              message: 'is less than',
            });
      case '<=':
        return isDate(type)
          ? t({
              comment:
                'Operator of a rule that shows an element of a form, between a date field and a date: Arrival "is no later than" 10 May 2024, that day included',
              message: 'is no later than',
            })
          : t({
              comment:
                'Operator of a rule that shows an element of a form, between a number field and a number: Age "is at most" 18, 18 included',
              message: 'is at most',
            });
      case '>':
        return isDate(type)
          ? t({
              comment:
                'Operator of a rule that shows an element of a form, between a date field and a date: Arrival "is after" 10 May 2024',
              message: 'is after',
            })
          : t({
              comment:
                'Operator of a rule that shows an element of a form, between a number field and a number: Age "is more than" 18',
              message: 'is more than',
            });
      case '>=':
        return isDate(type)
          ? t({
              comment:
                'Operator of a rule that shows an element of a form, between a date field and a date: Arrival "is no earlier than" 10 May 2024, that day included',
              message: 'is no earlier than',
            })
          : t({
              comment:
                'Operator of a rule that shows an element of a form, between a number field and a number: Age "is at least" 18, 18 included',
              message: 'is at least',
            });
      case 'in':
        return t({
          comment:
            'Operator of a rule that shows an element of a form, between a choice field and several of its options: Country "is one of" France, Belgium',
          message: 'is one of',
        });
      case 'not-in':
        return t({
          comment:
            'Operator of a rule that shows an element of a form, between a choice field and several of its options: Country "is none of" France, Belgium',
          message: 'is none of',
        });
      case 'includes':
        return t({
          comment:
            'Operator of a rule that shows an element of a form, between a field where several options are picked and one of them: Languages "includes" French',
          message: 'includes',
        });
      case 'excludes':
        return t({
          comment:
            'Operator of a rule that shows an element of a form, between a field where several options are picked and one of them: Languages "doesn\'t include" French',
          message: "doesn't include",
        });
      case 'blank?':
        return t({
          comment: 'Operator of a rule that shows an element of a form, after a field: Name "is empty"',
          message: 'is empty',
        });
      case 'present?':
        return t({
          comment: 'Operator of a rule that shows an element of a form, after a field: Name "is filled in"',
          message: 'is filled in',
        });
    }
  }

  /** A value as it is read, given the field it is compared to: a number in its unit, an option by its label. */
  function written(value: ConditionValue, source: ReturnType<SourceLookup>): string {
    if (typeof value === 'number') return quantity(i18n, value, source?.unit ?? null);
    if (typeof value === 'boolean') return String(value);
    if (isDate(source?.type)) return dateAsWritten(i18n, value);

    if (source?.options?.source === 'inline') {
      return source.options.items.find((option) => option.id === value)?.label ?? hole;
    }

    if (source?.options?.source === 'option_set') {
      return setOptions[setKey(source.options)]?.[value] ?? hole;
    }

    return value;
  }

  function clause(rule: ConditionRule, lookup: SourceLookup): ReactNode {
    const [operator, , ...values] = rule;
    const id = sourceOf(rule);
    const field = id === null ? undefined : lookup(id);
    const source = field?.label ?? hole;
    const all = values.map((value) => written(value, field));
    const value = all[0] ?? hole;

    // What a rule kept of the field it lost says nothing without it.
    if (id === null) return hole;

    switch (operator) {
      case null:
        return (
          <>
            <Field>{source}</Field> {hole}
          </>
        );
      case '=':
        if (values[0] === true) {
          return (
            <Trans comment="Rule that shows an element of a form; {source} is the label of a checkbox of the form">
              <Field>{source}</Field> is ticked
            </Trans>
          );
        }
        if (values[0] === false) {
          return (
            <Trans comment="Rule that shows an element of a form; {source} is the label of a checkbox of the form">
              <Field>{source}</Field> is not ticked
            </Trans>
          );
        }

        return (
          <Trans comment='Rule that shows an element of a form; {source} is the label of a field of the form and {value} a number, a date or one of its options, as in "Country is France"'>
            <Field>{source}</Field> is <Value>{value}</Value>
          </Trans>
        );
      case '!=':
        return (
          <Trans comment='Rule that shows an element of a form; {source} is the label of a field of the form and {value} a number or one of its options, as in "Country is not France"'>
            <Field>{source}</Field> is not <Value>{value}</Value>
          </Trans>
        );
      case '<':
        return isDate(field?.type) ? (
          <Trans comment="Rule that shows an element of a form; {source} is the label of a date field of the form and {value} a date">
            <Field>{source}</Field> is before <Value>{value}</Value>
          </Trans>
        ) : (
          <Trans comment="Rule that shows an element of a form; {source} is the label of a number field of the form and {value} a number, with its unit if it has one">
            <Field>{source}</Field> is less than <Value>{value}</Value>
          </Trans>
        );
      case '<=':
        return isDate(field?.type) ? (
          <Trans comment="Rule that shows an element of a form; {source} is the label of a date field of the form and {value} a date, which is included">
            <Field>{source}</Field> is no later than <Value>{value}</Value>
          </Trans>
        ) : (
          <Trans comment="Rule that shows an element of a form; {source} is the label of a number field of the form and {value} a number, with its unit if it has one, which is included">
            <Field>{source}</Field> is at most <Value>{value}</Value>
          </Trans>
        );
      case '>':
        return isDate(field?.type) ? (
          <Trans comment="Rule that shows an element of a form; {source} is the label of a date field of the form and {value} a date">
            <Field>{source}</Field> is after <Value>{value}</Value>
          </Trans>
        ) : (
          <Trans comment="Rule that shows an element of a form; {source} is the label of a number field of the form and {value} a number, with its unit if it has one">
            <Field>{source}</Field> is more than <Value>{value}</Value>
          </Trans>
        );
      case '>=':
        return isDate(field?.type) ? (
          <Trans comment="Rule that shows an element of a form; {source} is the label of a date field of the form and {value} a date, which is included">
            <Field>{source}</Field> is no earlier than <Value>{value}</Value>
          </Trans>
        ) : (
          <Trans comment="Rule that shows an element of a form; {source} is the label of a number field of the form and {value} a number, with its unit if it has one, which is included">
            <Field>{source}</Field> is at least <Value>{value}</Value>
          </Trans>
        );
      case 'in':
        return (
          <Trans comment='Rule that shows an element of a form; {source} is the label of a choice field of the form and the element that follows some of its options, as in "Country is one of France or Belgium"'>
            <Field>{source}</Field> is one of <Options items={all} />
          </Trans>
        );
      case 'not-in':
        return (
          <Trans comment='Rule that shows an element of a form; {source} is the label of a choice field of the form and the element that follows some of its options, as in "Country is none of France or Belgium"'>
            <Field>{source}</Field> is none of <Options items={all} />
          </Trans>
        );
      case 'includes':
        return (
          <Trans comment='Rule that shows an element of a form; {source} is the label of a field of the form where several options are picked and {value} one of them, as in "Languages includes French"'>
            <Field>{source}</Field> includes <Value>{value}</Value>
          </Trans>
        );
      case 'excludes':
        return (
          <Trans comment='Rule that shows an element of a form; {source} is the label of a field of the form where several options are picked and {value} one of them, as in "Languages doesn&apos;t include French"'>
            <Field>{source}</Field> doesn't include <Value>{value}</Value>
          </Trans>
        );
      case 'blank?':
        return (
          <Trans comment="Rule that shows an element of a form; {source} is the label of a field of the form">
            <Field>{source}</Field> is empty
          </Trans>
        );
      case 'present?':
        return (
          <Trans comment="Rule that shows an element of a form; {source} is the label of a field of the form">
            <Field>{source}</Field> is filled in
          </Trans>
        );
    }
  }

  /** What joins the rules of a condition: all of them have to hold, or any of them is enough. */
  function combinatorName(combinator: 'and' | 'or'): string {
    return combinator === 'and'
      ? t({
          comment:
            'Joins the rules that show an element of a form when all of them have to hold, as in "Age is at least 18 and Country is France"',
          message: 'and',
        })
      : t({
          comment:
            'Joins the rules that show an element of a form when any of them is enough, as in "Age is at least 18 or Country is France"',
          message: 'or',
        });
  }

  /**
   * The rules of the condition as they are read, each telling its field and its value apart from its words, and
   * what joins them. What a rule in the making lacks is left as `…`.
   */
  function clauses(condition: Condition, lookup: SourceLookup): { joint: string; clauses: ReactNode[] } {
    const { combinator, rules } = rulesOf(condition);

    return { joint: combinatorName(combinator), clauses: rules.map((rule) => clause(rule, lookup)) };
  }

  return { operatorName, combinatorName, clauses };
}
