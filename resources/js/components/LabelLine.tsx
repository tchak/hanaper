import { Plural } from '@lingui/react/macro';
import { useEffect, useRef, useState } from 'react';
import { Button } from 'react-aria-components';

import { type Label, LabelBadge } from './LabelBadge';
import { Tooltip } from './Tooltip';

/**
 * The labels of an application on a single line, as in a table, whose rows are all of one height: those that fit, then
 * how many don't, which names them. Assistive technology is given them all.
 */
export function LabelLine({ labels }: { labels: Label[] }) {
  const list = useRef<HTMLSpanElement>(null);
  const [shown, setShown] = useState(labels.length);
  const left = labels.slice(shown);

  useEffect(() => {
    const line = list.current;
    if (!line) return;

    // What doesn't fit wraps under the line, which hides it.
    const count = () => {
      const badges = [...line.children] as HTMLElement[];
      setShown(badges.filter((badge) => badge.offsetTop === badges[0].offsetTop).length);
    };
    const observer = new ResizeObserver(count);
    observer.observe(line);

    return () => observer.disconnect();
  }, [labels]);

  return (
    <span className="flex items-center gap-1">
      <span ref={list} className="flex h-5 min-w-0 flex-wrap gap-1 overflow-hidden">
        {labels.map((label) => (
          <span key={label.id} className="flex h-5 max-w-full min-w-0">
            <LabelBadge label={label} />
          </span>
        ))}
      </span>
      {left.length > 0 && (
        <Tooltip content={left.map(({ name }) => name).join(', ')} delay={300}>
          <Button className="shrink-0 cursor-default rounded-badge px-1 text-xs font-badge text-fg-muted -outline-offset-2 outline-focus data-focus-visible:outline-2">
            <span aria-hidden>+{left.length}</span>
            <span className="sr-only">
              <Plural
                comment="Accessible name of the +2 after the labels of an application in a table, which has no room for them all"
                value={left.length}
                one="# more label"
                other="# more labels"
              />
            </span>
          </Button>
        </Tooltip>
      )}
    </span>
  );
}
