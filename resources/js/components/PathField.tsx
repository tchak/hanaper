import { useLingui } from '@lingui/react/macro';
import { useEffect, useState } from 'react';

import { TextField } from './TextField';

/** How a path is written: lowercase letters and digits, in words separated by single hyphens. */
const slug = /^[a-z0-9]+(-[a-z0-9]+)*$/;
const maxLength = 100;

/** How long the user has to stop typing for before the server is asked. */
const pause = 300;

interface Answer<T> {
  url: string;
  data: T;
}

/**
 * The server's last answer to a question asked with a URL, once the user has stopped typing.
 * It may still be the answer to an earlier URL while the answer to this one is on its way.
 */
function useAnswer<T>(url: string | null): Answer<T> | undefined {
  const [answer, setAnswer] = useState<Answer<T>>();

  useEffect(() => {
    if (url === null) return;

    const controller = new AbortController();
    const timer = setTimeout(async () => {
      try {
        const response = await fetch(url, { signal: controller.signal, headers: { Accept: 'application/json' } });

        if (response.ok) setAnswer({ url, data: (await response.json()) as T });
      } catch {
        // Left unanswered, as when the request is aborted: saving the form checks the path again.
      }
    }, pause);

    return () => {
      clearTimeout(timer);
      controller.abort();
    };
  }, [url]);

  return answer;
}

/**
 * The path of a repository that is being named: the one the server suggests for the name, until
 * the user writes their own.
 */
export function useSuggestedPath(organizationId: string, name: string): [string, (path: string) => void] {
  const [own, setOwn] = useState<string>();
  const named = name.trim();
  const query = new URLSearchParams({ name: named });
  const answer = useAnswer<{ slug: string }>(
    own === undefined && named !== '' ? `/organizations/${organizationId}/path-suggestion?${query}` : null,
  );
  const suggested = named === '' ? '' : (answer?.data.slug ?? '');

  return [own ?? suggested, setOwn];
}

interface Props {
  /** The organisation of the repository that gets the path. It can take back the paths it released. */
  organizationId: string;
  /** The draft repository whose path is being changed, which may keep the one it has. */
  repositoryId?: string;
  value: string;
  onChange: (value: string) => void;
}

/** The field a path is typed in, which says as it is typed whether the path is available. */
export function PathField({ organizationId, repositoryId, value, onChange }: Props) {
  const { t } = useLingui();
  const isSlug = value.length <= maxLength && slug.test(value);
  const query = new URLSearchParams({ slug: value, ...(repositoryId && { repository: repositoryId }) });
  const url = isSlug ? `/organizations/${organizationId}/path-availability?${query}` : null;
  const answer = useAnswer<{ available: boolean }>(url);
  const isAvailable = answer?.url === url ? answer.data.available : undefined;

  let error: string | undefined;

  if (value !== '' && !isSlug) {
    error = t`Use lowercase letters and digits, in words separated by single hyphens.`;
  } else if (isAvailable === false) {
    error = t`This path is already taken.`;
  }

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
        isAvailable
          ? t({
              comment: '{value} is the path being typed, which ends the link',
              message: `This path is available. Applicants will start from /start/${value}`,
            })
          : t`The end of the link applicants start from, as in /start/research-grant`
      }
      // Left undefined rather than false, which would hide the errors the server sends back.
      isInvalid={error === undefined ? undefined : true}
      errorMessage={error}
      isRequired
    />
  );
}
