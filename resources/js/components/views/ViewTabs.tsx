import { useLingui } from '@lingui/react/macro';
import { Plus } from 'lucide-react';

import { IconButton } from '../IconButton';
import { Link } from '../Link';
import { type View, viewsPath } from './types';
import { ViewNamePopover } from './ViewNamePopover';

interface Props {
  repositoryId: string;
  views: View[];
  /** The view being shown. */
  current: View;
}

/** The tabs that lead to each of a reviewer's views of a repository's applications, and the button that adds one. */
export function ViewTabs({ repositoryId, views, current }: Props) {
  const { t } = useLingui();

  return (
    <nav
      aria-label={t({
        comment:
          "Accessible name of the tabs that lead to the views a reviewer keeps of a repository's applications table",
        message: 'Views',
      })}
      className="flex flex-wrap items-end gap-x-6 border-b border-line"
    >
      {views.map((view) => (
        <Link
          key={view.id}
          href={`/repositories/${repositoryId}/applications?view=${view.id}`}
          variant="tab"
          aria-current={view.id === current.id ? 'page' : undefined}
          className="max-w-56 truncate"
        >
          {view.name}
        </Link>
      ))}
      <div className="-ml-2 pb-1">
        <ViewNamePopover
          trigger={
            <IconButton
              label={t({
                comment:
                  "Accessible name of the button, after the tabs of a reviewer's views of the applications table, that adds a view",
                message: 'Add a view',
              })}
            >
              <Plus className="size-4" />
            </IconButton>
          }
          title={t({
            comment: "Accessible name of the form that adds a view of a repository's applications table",
            message: 'New view',
          })}
          submitLabel={t({
            comment: "Button that adds a view of a repository's applications table, once it is named",
            message: 'Add view',
          })}
          action={viewsPath(repositoryId)}
          method="post"
        />
      </div>
    </nav>
  );
}
