import { Trans, useLingui } from '@lingui/react/macro';

import type { SchemaNode } from '../schema/types';
import { answerTo } from './answers';
import { useForm } from './FormContext';
import { writtenAnswer } from './summary';

/** A field that only the option picked in a choice fills in: what it is answered, which is only read. */
export function ReadOnlyField({ field, row }: { field: SchemaNode; row: string | null }) {
  const { i18n } = useLingui();
  const { answers } = useForm();
  const written = writtenAnswer(i18n, field, answerTo(answers, field, row));

  return (
    <dl className="flex flex-col gap-1.5 text-sm">
      <dt className="font-medium text-fg">{field.label}</dt>
      <dd className="wrap-anywhere whitespace-pre-line text-fg">
        {written ?? (
          <span className="text-fg-subtle italic">
            <Trans comment="In an application form, in place of the answer to a field that applicants can't fill in themselves, for as long as it has none">
              Nothing yet
            </Trans>
          </span>
        )}
      </dd>
      <dd className="text-fg-subtle">
        {field.description && <p className="whitespace-pre-line">{field.description}</p>}
        <p>
          <Trans comment="In an application form, under a field that applicants can't fill in themselves: it goes by the option they pick in another field">
            Filled in from another of your answers.
          </Trans>
        </p>
      </dd>
    </dl>
  );
}
