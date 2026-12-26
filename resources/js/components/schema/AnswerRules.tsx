import { Trans, useLingui } from '@lingui/react/macro';

import { DatePicker } from '../DatePicker';
import { NumberField } from '../NumberField';
import { Switch } from '../Switch';
import { boundsOf, canBeReadOnly, earlier, isReadOnly, type NodeFormData, present, type SetProperty } from './nodeForm';
import { PropertyGroup } from './PropertyGroup';
import { isText } from './types';
import { symbolOf } from './units';

interface Props {
  data: NodeFormData;
  set: SetProperty;
  /** How many decimals a decimal number keeps. */
  decimals: number;
  /** How many characters a text field can be let take at most. */
  maxTextLength: number;
  /** Whether applications are approved as they are submitted, which a field the reviewers have to fill in prevents. */
  approvesOnSubmission: boolean;
  /** Whether a choice that applicants pick an option of fills it in, which an application is approved with. */
  isFilledByApplicants: boolean;
  /** The label of the choice that fills it in, if one does. */
  filledBy: string | null;
  onPastChange: (past: boolean) => void;
  onPositiveChange: (positive: boolean) => void;
  onBoundedChange: (bounded: boolean) => void;
}

const withoutDecimals = { maximumFractionDigits: 0 };

/** What an answer has to respect: being given at all, and what its type can hold it to. */
export function AnswerRules({
  data,
  set,
  decimals,
  maxTextLength,
  approvesOnSubmission,
  isFilledByApplicants,
  filledBy,
  onPastChange,
  onPositiveChange,
  onBoundedChange,
}: Props) {
  const { t, i18n } = useLingui();
  const type = data.kind;
  const numberFormat = type === 'float' ? { maximumFractionDigits: decimals } : withoutDecimals;
  const boundUnit = data.unit ? symbolOf(i18n, data.unit) : undefined;
  const withTime = type === 'datetime';
  // A date in the past can't be bounded past today, or now.
  const pastLimit = data.past ? present(withTime) : null;
  // Nor can a positive number be bounded below zero.
  const lowestBound = data.positive ? 0 : undefined;

  return (
    <PropertyGroup
      title={
        <Trans comment="Heading in the properties of a field of a form, above the settings for what an answer has to respect, such as being given at all or staying within a range">
          Rules
        </Trans>
      }
    >
      {canBeReadOnly(data) && (
        <Switch
          name="read_only"
          isSelected={data.read_only}
          onChange={(isSelected) => set('read_only', isSelected)}
          description={
            !data.read_only ? (
              <Trans comment="Under the switch that makes a field of a form read-only: what turning it on does">
                Only the option picked in a choice fills it in: applicants see it, and can't change it.
              </Trans>
            ) : filledBy === null ? (
              <Trans comment="Under the switch that makes a field of a form read-only, when it is on and no choice field fills the field in yet">
                No choice fills it in yet. Before you publish the form, have the options of a choice that comes before
                this field fill it in.
              </Trans>
            ) : (
              <Trans comment="Under the switch that makes a field of a form read-only, when it is on; {filledBy} is the label of the choice field whose option fills it in">
                The option picked in “{filledBy}” fills it in.
              </Trans>
            )
          }
        >
          <Trans comment="Switch in the properties of a field of a form: applicants see the field, and can't fill it in or change it">
            Read-only
          </Trans>
        </Switch>
      )}
      {!isReadOnly(data) && rules()}
    </PropertyGroup>
  );

  function rules() {
    return (
      <>
        <Switch name="required" isSelected={data.required} onChange={(isSelected) => set('required', isSelected)}>
          {data.audience === 'reviewers' ? (
            <Trans comment="Switch in the properties of a field of a form that only the reviewers of an application see: they have to fill the field in before they decide on the application">
              Reviewers have to fill it in
            </Trans>
          ) : (
            <Trans comment="Switch in the properties of a field of a form: applicants have to fill the field in">
              Applicants have to fill it in
            </Trans>
          )}
        </Switch>
        {approvesOnSubmission && data.audience === 'reviewers' && data.required && (
          <p
            role="note"
            className="rounded-box border border-warning-line bg-warning-soft px-4 py-3 text-sm text-warning-soft-fg"
          >
            {isFilledByApplicants ? (
              <Trans comment="Warning in the properties of a field of a form that only reviewers see and have to fill in, and that is filled in by the option applicants pick in another field; 'One' is an application">
                Applications are approved as soon as they are submitted. One whose applicant picks no option that fills
                this field in stays under review instead, until its reviewers decide on it.
              </Trans>
            ) : (
              <Trans comment="Warning in the properties of a field of a form that only reviewers see and have to fill in; 'One' is an application">
                Applications are approved as soon as they are submitted. One that needs this field filled in stays under
                review instead, until its reviewers decide on it.
              </Trans>
            )}
          </p>
        )}
        {isText(type) && (
          <NumberField
            name="max_length"
            label={t({
              comment: 'Label of the field for how many characters a text field of a form takes at most',
              message: 'Maximum length',
            })}
            value={data.max_length}
            onChange={(value) => set('max_length', value)}
            minValue={1}
            maxValue={maxTextLength}
            formatOptions={withoutDecimals}
          />
        )}
        {boundsOf(type) === 'date' && (
          <Switch name="past" isSelected={data.past} onChange={onPastChange}>
            <Trans comment="Switch in the properties of a date field of a form: applicants can only give a date that has already passed, such as a date of birth">
              The date has to be in the past
            </Trans>
          </Switch>
        )}
        {boundsOf(type) === 'date' && (
          <>
            <Switch isSelected={data.bounded} onChange={onBoundedChange}>
              <Trans comment="Switch in the properties of a date field of a form: the date has to lie between an earliest and a latest date">
                Limit the date to a range
              </Trans>
            </Switch>
            {data.bounded && (
              // A date and a time fits half of the drawer at its full width, not half of a narrow screen.
              <div className={`grid gap-3 ${withTime ? 'sm:grid-cols-2' : 'grid-cols-2'}`}>
                <DatePicker
                  name="earliest"
                  label={t({
                    comment: 'Label of the field for the earliest date a date field of a form takes',
                    message: 'Earliest',
                  })}
                  value={data.earliest}
                  onChange={(value) => set('earliest', value)}
                  withTime={withTime}
                  maxValue={earlier(data.latest, pastLimit)}
                />
                <DatePicker
                  name="latest"
                  label={t({
                    comment: 'Label of the field for the latest date a date field of a form takes',
                    message: 'Latest',
                  })}
                  value={data.latest}
                  onChange={(value) => set('latest', value)}
                  withTime={withTime}
                  minValue={data.earliest}
                  maxValue={pastLimit}
                />
              </div>
            )}
          </>
        )}
        {boundsOf(type) === 'number' && (
          <>
            <Switch name="positive" isSelected={data.positive} onChange={onPositiveChange}>
              <Trans comment="Switch in the properties of a number field of a form: applicants can't give a negative number, but can give zero, as for a number of children">
                The number has to be positive or zero
              </Trans>
            </Switch>
            <Switch isSelected={data.bounded} onChange={onBoundedChange}>
              <Trans comment="Switch in the properties of a number field of a form: the number has to lie between a minimum and a maximum">
                Limit the number to a range
              </Trans>
            </Switch>
            {data.bounded && (
              <div className="grid grid-cols-2 gap-3">
                <NumberField
                  name="min"
                  label={t({
                    comment: 'Label of the field for the smallest number a field of a form takes',
                    message: 'Minimum',
                  })}
                  value={data.min}
                  onChange={(value) => set('min', value)}
                  minValue={lowestBound}
                  formatOptions={numberFormat}
                  unit={boundUnit}
                />
                <NumberField
                  name="max"
                  label={t({
                    comment: 'Label of the field for the largest number a field of a form takes',
                    message: 'Maximum',
                  })}
                  value={data.max}
                  onChange={(value) => set('max', value)}
                  minValue={lowestBound}
                  formatOptions={numberFormat}
                  unit={boundUnit}
                />
              </div>
            )}
          </>
        )}
      </>
    );
  }
}
