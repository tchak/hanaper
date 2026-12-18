import { router, usePage } from '@inertiajs/react';
import { Trans, useLingui } from '@lingui/react/macro';
import { Check, CircleAlert, Send } from 'lucide-react';
import { Fragment, type ReactNode, useEffect, useRef, useState } from 'react';
import { type Key, Wizard, WizardPanel, WizardPanels, WizardStep, WizardStepList } from 'react-aria-components';

import { Button } from '../Button';
import { Card } from '../Card';
import { muted } from '../styles';
import type { SchemaNode } from '../schema/types';
import { pageIn, stepIn, urlOf } from './pages';

/** A step after the pages, which is no page of the form: it is never ticked, and left out of their count. */
export interface FinalStep {
  /** Its key in the URL, which no node can have. */
  id: string;
  label: string;
  content: ReactNode;
  /** What goes under it in place of the button to the next page, such as the one that sends what it holds. */
  action?: ReactNode;
}

interface Props {
  /** The pages the answers don't hide. */
  pages: SchemaNode[];
  /** The ids of the pages that are filled in. */
  completed?: string[];
  /** The ids of the pages that hold what the server refused of a submission. */
  invalid?: string[];
  /** What a page holds, under its title. */
  children: (page: SchemaNode) => ReactNode;
  final?: FinalStep;
}

const step = [
  // The marker sits between two lines, with the title of the page under it.
  'group grid flex-1 grid-cols-[1fr_auto_1fr] items-center gap-2 text-center text-sm text-fg-muted cursor-default outline-none data-hovered:text-fg data-selected:font-medium data-selected:text-fg',
  // Each step draws its half of the line to each of its neighbours.
  'before:col-start-1 before:row-start-1 before:border-t before:border-line first:before:invisible',
  'after:col-start-3 after:row-start-1 after:border-t after:border-line last:after:invisible',
].join(' ');

const marker =
  'col-start-2 row-start-1 flex size-6 items-center justify-center rounded-full border text-xs outline-offset-2 outline-focus group-data-focus-visible:outline-2';

/**
 * The pages of a form, one at a time, with the steps they make above them and buttons to go from one to the next. The
 * page shown is the one the URL names, so that it is kept when the page is loaded again and the browser's history goes
 * back through them.
 */
export function FormPages({ pages, completed = [], invalid = [], children, final }: Props) {
  const { t } = useLingui();
  const { url } = usePage();
  const page = pageIn(url, pages);
  const current = final && stepIn(url) === final.id ? final.id : page?.id;
  const heading = useRef<HTMLHeadingElement>(null);
  const [hasMoved, setHasMoved] = useState(false);

  // A page that is gone to is read from its title, as one that is loaded is.
  useEffect(() => {
    if (!hasMoved) return;

    window.scrollTo({ top: 0 });
    heading.current?.focus();
  }, [current, hasMoved]);

  if (current === undefined) return null;

  const steps = [...pages.map(({ id }) => id), ...(final ? [final.id] : [])];
  const index = steps.indexOf(current);
  const [number, count] = [pages.findIndex(({ id }) => id === current) + 1, pages.length];
  const isFinal = current === final?.id;

  function go(page: Key) {
    setHasMoved(true);
    router.push({ url: urlOf(url, String(page)), preserveState: true });
  }

  return (
    <Wizard
      selectedKey={current}
      onSelectionChange={go}
      completedKeys={completed}
      allowsSelectingIncompleteSteps
      className="flex flex-col gap-6"
    >
      {count > 1 && !isFinal && (
        <p className={`${muted} sm:hidden`}>
          <Trans comment="Above a page of an application's form, on a small screen, as in Page 2 of 5">
            Page {number} of {count}
          </Trans>
        </p>
      )}
      {/* The steps make the pages the panels show, so they are kept when a single one has no need of them. */}
      <WizardStepList
        aria-label={t({
          comment: 'Accessible name of the list of the pages of an application form',
          message: 'Pages',
        })}
        className={steps.length > 1 ? 'hidden sm:flex' : 'hidden'}
      >
        {pages.map((page) => {
          const isInvalid = invalid.includes(page.id);

          return (
            <WizardStep key={page.id} id={page.id} className={step}>
              {({ isSelected, isCompleted, stepNumber }) => (
                <>
                  <span
                    aria-hidden
                    className={`${marker} ${
                      isInvalid
                        ? 'border-error bg-surface text-error'
                        : isSelected || isCompleted
                          ? 'border-primary bg-primary text-primary-fg'
                          : 'border-field-line bg-surface'
                    }`}
                  >
                    {isInvalid ? (
                      <CircleAlert className="size-3.5" />
                    ) : isCompleted ? (
                      <Check className="size-3.5" />
                    ) : (
                      stepNumber
                    )}
                  </span>
                  <span className="col-span-full row-start-2 truncate px-1 group-data-hovered:underline">
                    {page.label}
                    {isInvalid && (
                      <span className="sr-only">
                        {' '}
                        <Trans comment="After the title of a page of an application form, in the list of its pages, when the server refused some of its answers on submission">
                          (has errors)
                        </Trans>
                      </span>
                    )}
                  </span>
                </>
              )}
            </WizardStep>
          );
        })}
        {final && (
          <WizardStep id={final.id} className={step}>
            {({ isSelected }) => (
              <>
                <span
                  aria-hidden
                  className={`${marker} ${isSelected ? 'border-primary bg-primary text-primary-fg' : 'border-field-line bg-surface'}`}
                >
                  <Send className="size-3.5" />
                </span>
                <span className="col-span-full row-start-2 truncate px-1 group-data-hovered:underline">
                  {final.label}
                </span>
              </>
            )}
          </WizardStep>
        )}
      </WizardStepList>
      <WizardPanels>
        {pages.map((page) => (
          <WizardPanel key={page.id} id={page.id} className="outline-none">
            <Card className="flex flex-col gap-6">
              <header className="flex flex-col gap-1">
                <h2 ref={heading} tabIndex={-1} className="text-lg font-heading outline-none">
                  {page.label}
                </h2>
                {page.description && <p className={`${muted} whitespace-pre-line`}>{page.description}</p>}
              </header>
              {children(page)}
            </Card>
          </WizardPanel>
        ))}
        {final && (
          <WizardPanel id={final.id} className="outline-none">
            <Card className="flex flex-col gap-6">
              <h2 ref={heading} tabIndex={-1} className="text-lg font-heading outline-none">
                {final.label}
              </h2>
              {final.content}
            </Card>
          </WizardPanel>
        )}
      </WizardPanels>
      {(steps.length > 1 || isFinal) && (
        <div className="flex justify-between gap-4">
          {index > 0 ? (
            <Button slot="previous" variant="secondary">
              <Trans comment="Button under a page of an application's form, which goes to the page before">
                Previous
              </Trans>
            </Button>
          ) : (
            <span />
          )}
          {/* Apart, by their keys: the click on Next would otherwise go on to the button that takes its place. */}
          {index < steps.length - 1 ? (
            <Button key="next" slot="next">
              <Trans comment="Button under a page of an application's form, which goes to the page after">Next</Trans>
            </Button>
          ) : (
            <Fragment key="final">{final?.action}</Fragment>
          )}
        </div>
      )}
    </Wizard>
  );
}
