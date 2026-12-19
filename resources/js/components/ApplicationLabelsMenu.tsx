import { router } from '@inertiajs/react';
import { Trans, useLingui } from '@lingui/react/macro';
import { Tag } from 'lucide-react';
import type { Selection } from 'react-aria-components';

import { Button } from './Button';
import { type Label, LabelBadge } from './LabelBadge';
import { Menu, MenuItem } from './Menu';

interface Props {
  /** Where a label is put on the application, and under which it is taken off. */
  action: string;
  /** The labels of the repository, in the order they were added. */
  labels: Label[];
  /** The labels the application is marked with, in the order they were put on it. */
  chosen: Label[];
}

/** What a reviewer marks an application with, picking each of its repository's labels or leaving it out. */
export function ApplicationLabelsMenu({ action, labels, chosen }: Props) {
  const { t } = useLingui();

  function choose(selection: Selection) {
    const picked = (label: Label) => selection === 'all' || selection.has(label.id);
    const has = (label: Label) => chosen.some((other) => other.id === label.id);
    // A click ticks or unticks one label, which is all that is sent: another reviewer may have put on or taken
    // off the others meanwhile.
    const putOn = labels.filter((label) => picked(label) && !has(label));
    const takenOff = chosen.filter((label) => !picked(label));
    // Those put on come after those the application has, as the server keeps them.
    const marked = [...chosen.filter(picked), ...putOn];

    const options = {
      preserveScroll: true,
      // The menu stays open, to pick another label.
      preserveState: true,
      optimistic: (props: Record<string, unknown>) => ({
        application: { ...(props.application as object), labels: marked },
      }),
    };

    for (const label of putOn) {
      router.post(action, { label_id: label.id }, options);
    }
    for (const label of takenOff) {
      router.delete(`${action}/${label.id}`, options);
    }
  }

  return (
    <Menu
      trigger={
        <Button variant="secondary" className="gap-2">
          <Tag aria-hidden className="size-4" />
          <Trans comment="Button on the page of an application a reviewer reads, that opens the list of the labels to mark it with">
            Labels
          </Trans>
        </Button>
      }
      selectionMode="multiple"
      selectedKeys={chosen.map((label) => label.id)}
      onSelectionChange={choose}
      empty={
        <Trans comment="In the list of the labels to mark an application with, when its repository has none">
          This repository has no labels.
        </Trans>
      }
      search={{
        label: t({
          comment: 'Accessible name of the field that searches the labels to mark an application with',
          message: 'Search labels',
        }),
        notFound: (
          <Trans comment="In the list of the labels to mark an application with, when none has what was searched for">
            No label found.
          </Trans>
        ),
      }}
    >
      {labels.map((label) => (
        <MenuItem key={label.id} id={label.id} textValue={label.name}>
          <LabelBadge label={label} />
        </MenuItem>
      ))}
    </Menu>
  );
}
