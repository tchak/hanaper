import { type ReactNode, useId } from 'react';
import { FileTrigger } from 'react-aria-components';

import { Button } from './Button';

interface Props {
  /** What the button that opens the files of the user says. */
  label: string;
  description?: ReactNode;
  /** The file that was picked, if any. */
  value: File | null;
  onChange: (file: File) => void;
  /** The kinds of files to pick from, by their extensions or their types: `.csv`, `text/plain`. */
  accept: string[];
}

/** A file of the user's, which a button picks and whose name is then told. */
export function FileField({ label, description, value, onChange, accept }: Props) {
  const id = useId();

  return (
    <div className="flex flex-col gap-1.5">
      <div className="flex items-center gap-3">
        <FileTrigger
          acceptedFileTypes={accept}
          onSelect={(files) => {
            const file = files?.item(0);

            if (file) onChange(file);
          }}
        >
          <Button variant="secondary" aria-describedby={description ? id : undefined}>
            {label}
          </Button>
        </FileTrigger>
        {/* Kept while there is no file, so that the one that is picked is announced. */}
        <span role="status" className="min-w-0 truncate text-sm text-fg">
          {value?.name}
        </span>
      </div>
      {description && (
        <p id={id} className="text-sm text-fg-subtle">
          {description}
        </p>
      )}
    </div>
  );
}
