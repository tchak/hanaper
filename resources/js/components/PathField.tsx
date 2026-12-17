import { useLingui } from '@lingui/react/macro';
import { useState } from 'react';

import { useAnswer } from '../useAnswer';
import { useLiveCheck } from '../useLiveCheck';
import { TextField } from './TextField';

/**
 * The path of a repository that is being named: the one the server suggests for the name, until
 * the user writes their own.
 */
export function useSuggestedPath(organizationId: string, name: string): [string, (path: string) => void] {
  const [own, setOwn] = useState<string>();
  const named = name.trim();
  const query = new URLSearchParams({ name: named });
  const { answer } = useAnswer<{ slug: string }>(
    own === undefined && named !== '' ? `/organizations/${organizationId}/path-suggestion?${query}` : null,
  );
  const suggested = named === '' ? '' : (answer?.data.slug ?? '');

  return [own ?? suggested, setOwn];
}

interface Props {
  value: string;
  onChange: (value: string) => void;
}

/** The field a path is typed in, which says as it is typed whether the repository of the form can take the path. */
export function PathField({ value, onChange }: Props) {
  const { t } = useLingui();
  const { hasPassed, error } = useLiveCheck('path', value);

  return (
    <TextField
      label={t({
        comment: 'Label of the field for the path of a repository: what the link applicants start from ends with',
        message: 'Path',
      })}
      name="path"
      value={value}
      onChange={onChange}
      description={
        hasPassed
          ? t({
              comment: '{value} is the path being typed, which ends the link',
              message: `This path is available. Applicants will start from /start/${value}`,
            })
          : t`The end of the link applicants start from, as in /start/research-grant`
      }
      isInvalid={error !== undefined}
      errorMessage={error}
      isRequired
    />
  );
}
