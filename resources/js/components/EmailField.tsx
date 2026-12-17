import { useState } from 'react';

import { useLiveCheck } from '../useLiveCheck';
import { TextField, type TextFieldProps } from './TextField';

/** What looks like a whole address. Short of that, all the server could say is that it isn't one yet. */
const address = /^\S+@\S+\.\S{2,}$/;

/** The `email` field of a precognitive form: it says as it is typed what the server has against the address. */
export function EmailField(props: Pick<TextFieldProps, 'label' | 'description' | 'autoComplete'>) {
  const [value, setValue] = useState('');
  const { error } = useLiveCheck('email', value, address.test(value.trim()));

  return (
    <TextField
      {...props}
      name="email"
      type="email"
      value={value}
      onChange={setValue}
      isInvalid={error !== undefined}
      errorMessage={error}
      isRequired
    />
  );
}
