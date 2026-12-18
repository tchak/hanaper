import { type DateValue, parseDate, parseDateTime } from '@internationalized/date';
import { Trans } from '@lingui/react/macro';
import { CalendarIcon, ChevronLeft, ChevronRight } from 'lucide-react';
import {
  DatePicker as AriaDatePicker,
  type DatePickerProps as AriaDatePickerProps,
  Button,
  Calendar,
  CalendarCell,
  CalendarGrid,
  CalendarGridBody,
  CalendarGridHeader,
  CalendarHeaderCell,
  CalendarHeading,
  DateInput,
  DateSegment,
  FieldError,
  Group,
  Label,
  Popover,
  Text,
} from 'react-aria-components';

export interface DatePickerProps extends Omit<
  AriaDatePickerProps<DateValue>,
  'className' | 'children' | 'value' | 'onChange' | 'minValue' | 'maxValue' | 'granularity'
> {
  label: string;
  description?: string;
  /** What is wrong with the value, shown while `isInvalid` is set. */
  errorMessage?: string;
  /** Written out, as `2024-05-10`, or with a time as `2024-05-10T14:30:00`. None while the field is empty. */
  value: string | null;
  onChange: (value: string | null) => void;
  /** Whether a time of day, to the minute, comes with the date. */
  withTime?: boolean;
  /** The earliest and the latest that can be picked, written out as the value is. */
  minValue?: string | null;
  maxValue?: string | null;
}

/** A date, or a date and a time, typed in or picked from a calendar. */
export function DatePicker({
  label,
  description,
  errorMessage,
  value,
  onChange,
  withTime = false,
  minValue,
  maxValue,
  ...props
}: DatePickerProps) {
  const parse = (written: string | null | undefined) =>
    written ? (withTime ? parseDateTime(written) : parseDate(written)) : null;

  return (
    <AriaDatePicker
      validationBehavior="aria"
      {...props}
      value={parse(value)}
      onChange={(date) => onChange(date ? date.toString() : null)}
      minValue={parse(minValue)}
      maxValue={parse(maxValue)}
      granularity={withTime ? 'minute' : 'day'}
      className="group flex flex-col gap-1.5"
    >
      <Label className="text-sm font-medium text-fg">
        {props.isRequired ? (
          label
        ) : (
          <Trans comment="Form field label, followed by a marker saying the field may be left empty">
            {label} <span className="font-normal text-fg-subtle">(optional)</span>
          </Trans>
        )}
      </Label>
      <Group className="flex items-center rounded-field border-(length:--field-border-width) border-b-(length:--field-border-bottom-width) border-field-line bg-field ps-3 pe-1 text-sm text-fg outline-offset-0 outline-focus group-data-invalid:border-error data-focus-within:outline-2">
        <DateInput className="flex flex-1 flex-wrap py-2">
          {(segment) => (
            <DateSegment
              segment={segment}
              className="rounded-xs px-px tabular-nums outline-none data-focused:bg-primary data-focused:text-primary-fg data-placeholder:text-fg-subtle"
            />
          )}
        </DateInput>
        <Button className="inline-flex size-7 shrink-0 items-center justify-center rounded-control text-fg-muted outline-offset-0 outline-focus data-focus-visible:outline-2 data-hovered:bg-subtle data-hovered:text-fg data-pressed:bg-subtle-strong">
          <CalendarIcon aria-hidden className="size-4" />
        </Button>
      </Group>
      {description && (
        <Text slot="description" className="text-sm text-fg-subtle">
          {description}
        </Text>
      )}
      <FieldError className="text-sm text-error">{errorMessage}</FieldError>
      <Popover className="rounded-control border border-line bg-surface p-3 text-fg shadow-lg">
        <Calendar className="flex flex-col gap-3">
          <header className="flex items-center gap-2">
            <Button slot="previous" className={navigation}>
              <ChevronLeft aria-hidden className="size-4" />
            </Button>
            <CalendarHeading className="flex-1 text-center text-sm font-medium text-fg" />
            <Button slot="next" className={navigation}>
              <ChevronRight aria-hidden className="size-4" />
            </Button>
          </header>
          <CalendarGrid className="border-separate border-spacing-0.5 text-sm">
            <CalendarGridHeader>
              {(day) => (
                <CalendarHeaderCell className="pb-1 text-xs font-medium text-fg-muted">{day}</CalendarHeaderCell>
              )}
            </CalendarGridHeader>
            <CalendarGridBody>
              {(date) => (
                <CalendarCell
                  date={date}
                  className="flex size-8 cursor-default items-center justify-center rounded-item text-fg outline-offset-0 outline-focus data-disabled:text-fg-subtle data-focus-visible:outline-2 data-hovered:bg-subtle data-outside-month:hidden data-pressed:bg-subtle-strong data-selected:bg-primary data-selected:text-primary-fg data-unavailable:text-fg-subtle data-unavailable:line-through"
                />
              )}
            </CalendarGridBody>
          </CalendarGrid>
        </Calendar>
      </Popover>
    </AriaDatePicker>
  );
}

const navigation =
  'inline-flex size-7 items-center justify-center rounded-control text-fg-muted outline-offset-0 outline-focus data-disabled:opacity-40 data-focus-visible:outline-2 data-hovered:bg-subtle data-hovered:text-fg';
