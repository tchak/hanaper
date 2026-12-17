import { Trans } from '@lingui/react/macro';

import type { OptionRefusal } from './setEdits';

/** What the server refuses of the options of a choice whose own fields aren't there to tell it. */
export function OptionRefusals({ refusals }: { refusals: OptionRefusal[] }) {
  if (refusals.length === 0) return null;

  return (
    <ul role="alert" className="flex flex-col gap-1 text-sm text-error">
      {refusals.map(({ label, message }, index) => (
        <li key={index}>
          <Trans comment="What is wrong with an option of a choice field that isn't shown: {label} is what the option is called, and {message} a sentence, as in “Paris: The label is required.”">
            {label}: {message}
          </Trans>
        </li>
      ))}
    </ul>
  );
}
