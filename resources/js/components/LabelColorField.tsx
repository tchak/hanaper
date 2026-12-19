import { useLingui } from '@lingui/react/macro';
import { FieldError, Label, Radio, RadioGroup, type RadioGroupProps } from 'react-aria-components';

import { FieldLabel } from './FieldLabel';
import { type LabelColor, labelColorNames, labelColors, labelTones } from './LabelBadge';

interface Props extends Pick<RadioGroupProps, 'name' | 'isRequired'> {
  label: string;
  defaultValue?: LabelColor;
}

/** The colours of the palette a label takes one of, each shown as a label of that colour with its name. */
export function LabelColorField({ label, defaultValue, ...props }: Props) {
  const { i18n } = useLingui();

  return (
    <RadioGroup
      validationBehavior="aria"
      orientation="horizontal"
      defaultValue={defaultValue}
      {...props}
      className="flex flex-col gap-2"
    >
      <Label className="text-sm font-medium text-fg">
        <FieldLabel label={label} isRequired={props.isRequired} />
      </Label>
      <div className="flex flex-wrap gap-2">
        {labelColors.map((color) => (
          <Radio
            key={color}
            value={color}
            className={`cursor-default rounded-badge px-2.5 py-1 text-xs font-badge outline-offset-2 outline-focus ring-current ring-offset-2 ring-offset-surface data-focus-visible:outline-2 data-selected:ring-2 ${labelTones[color]}`}
          >
            {i18n._(labelColorNames[color])}
          </Radio>
        ))}
      </div>
      <FieldError className="text-sm text-error" />
    </RadioGroup>
  );
}
