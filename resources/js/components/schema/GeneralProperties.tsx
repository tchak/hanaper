import { Trans, useLingui } from '@lingui/react/macro';
import type { ReactNode } from 'react';

import { Select } from '../Select';
import { Switch } from '../Switch';
import { TextField } from '../TextField';
import type { NodeFormData, SetProperty } from './nodeForm';
import { PropertyGroup } from './PropertyGroup';
import type { AudienceLock } from './types';

interface Props {
  data: NodeFormData;
  set: SetProperty;
  /** Why the node has to be for the reviewers only, when it does. */
  lock: AudienceLock | null;
  onAudienceChange: (audience: NodeFormData['audience']) => void;
  /** Whether to start with the label. It is for the drawer that opens, not for the tab that is gone back to. */
  autoFocus: boolean;
  /** What is particular to the fields, ahead of who gets to see the node. */
  children: ReactNode;
}

/** What every node has: its label, its description and who it is for, which is everyone for a page. */
export function GeneralProperties({ data, set, lock, onAudienceChange, autoFocus, children }: Props) {
  const { t } = useLingui();

  return (
    <>
      <TextField
        name="label"
        label={t({ comment: 'Label of the field for the label of an element of a form', message: 'Label' })}
        value={data.label}
        onChange={(value) => set('label', value)}
        isRequired
        autoFocus={autoFocus}
      />
      <TextField
        name="description"
        label={t({
          comment: 'Label of the field for the text that explains an element of a form to applicants',
          message: 'Description',
        })}
        value={data.description}
        onChange={(value) => set('description', value)}
        multiline
      />
      {data.kind === 'notice' && (
        <Select
          label={t({
            comment: 'Label of the field that says whether a notice of a form explains or warns',
            message: 'Level',
          })}
          selectedKey={data.level}
          onSelectionChange={(key) => set('level', key === 'warning' ? 'warning' : 'info')}
          options={[
            {
              id: 'info',
              name: t({
                comment: 'Level of a notice of a form that explains something',
                message: 'Information',
              }),
            },
            {
              id: 'warning',
              name: t({ comment: 'Level of a notice of a form that warns of something', message: 'Warning' }),
            },
          ]}
        />
      )}
      {children}
      {data.kind !== 'page' && (
        <PropertyGroup
          title={
            <Trans comment="Heading in the properties of an element of a form, above the setting for who gets to see it">
              Visibility
            </Trans>
          }
        >
          <Switch
            name="audience"
            isSelected={data.audience === 'reviewers'}
            onChange={(isSelected) => onAudienceChange(isSelected ? 'reviewers' : 'everyone')}
            isDisabled={lock !== null}
            description={
              lock === 'parent' ? (
                <Trans comment="Under the switch that keeps an element of a form to reviewers, when it can't be turned off">
                  It is inside an element for reviewers only, so it is for them too.
                </Trans>
              ) : lock === 'published' ? (
                <Trans comment="Under the switch that keeps an element of a form to reviewers, when it can't be turned off">
                  It was published for reviewers only, and can no longer be opened to applicants.
                </Trans>
              ) : (
                <Trans comment="Under the switch that keeps an element of a form to reviewers: what turning it on does">
                  Applicants neither see it nor fill it in.
                </Trans>
              )
            }
          >
            <Trans comment="Switch in the properties of an element of a form: only the reviewers of an application see the element, not the applicant">
              For reviewers only
            </Trans>
          </Switch>
        </PropertyGroup>
      )}
    </>
  );
}
