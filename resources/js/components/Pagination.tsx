import { Trans, useLingui } from '@lingui/react/macro';
import type { ReactNode } from 'react';

import { Button } from './Button';
import { Link } from './Link';

/** One page of a list, as the server's paginator sends it. */
export interface Paginated<T> {
  data: T[];
  current_page: number;
  last_page: number;
  /** How many items the list has, over all its pages. */
  total: number;
  prev_page_url: string | null;
  next_page_url: string | null;
}

/** Says which page of a list is shown, and leads to the pages around it. Renders nothing for a list that fits on one page. */
export function Pagination({ page }: { page: Paginated<unknown> }) {
  const { current_page: current, last_page: last } = page;

  if (last <= 1) return null;

  return (
    <Pages current={current} last={last}>
      {page.prev_page_url && (
        <Link href={page.prev_page_url} variant="secondary">
          <Trans comment="Link under a long list, to the page of it that comes before the one shown">Previous</Trans>
        </Link>
      )}
      {page.next_page_url && (
        <Link href={page.next_page_url} variant="secondary">
          <Trans comment="Link under a long list, to the page of it that comes after the one shown">Next</Trans>
        </Link>
      )}
    </Pages>
  );
}

interface PageButtonsProps {
  current: number;
  last: number;
  onChange: (page: number) => void;
}

/** As `Pagination`, for a list that is shown a page at a time without leaving the page it is on. */
export function PageButtons({ current, last, onChange }: PageButtonsProps) {
  if (last <= 1) return null;

  return (
    <Pages current={current} last={last}>
      <Button variant="secondary" isDisabled={current <= 1} onPress={() => onChange(current - 1)}>
        <Trans comment="Button under a long list, that shows the page of it that comes before the one shown">
          Previous
        </Trans>
      </Button>
      <Button variant="secondary" isDisabled={current >= last} onPress={() => onChange(current + 1)}>
        <Trans comment="Button under a long list, that shows the page of it that comes after the one shown">Next</Trans>
      </Button>
    </Pages>
  );
}

/** Which page of a list is shown, with what leads to the pages around it. */
function Pages({ current, last, children }: { current: number; last: number; children: ReactNode }) {
  const { t } = useLingui();

  return (
    <nav
      aria-label={t({
        comment: 'Accessible name of the links under a long list that lead to its previous and next pages',
        message: 'Pages',
      })}
      className="flex flex-wrap items-center justify-between gap-x-4 gap-y-2"
    >
      <p className="text-sm text-fg-muted">
        <Trans comment="Under a long list shown a page at a time; {current} and {last} are page numbers">
          Page {current} of {last}
        </Trans>
      </p>
      <span className="flex gap-2">{children}</span>
    </nav>
  );
}
