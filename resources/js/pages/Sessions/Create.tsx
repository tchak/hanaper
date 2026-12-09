import { Button } from '../../components/Button';
import { Form } from '../../components/Form';
import { Link } from '../../components/Link';
import { TextField } from '../../components/TextField';
import { GuestLayout } from '../../layouts/GuestLayout';

export default function Create() {
  return (
    <GuestLayout
      title="Sign in"
      footer={
        <>
          No account yet? <Link href="/signup">Sign up</Link>
        </>
      }
    >
      <Form action="/signin" method="post" className="flex flex-col gap-4">
        {({ processing }) => (
          <>
            <TextField label="Email" name="email" type="email" autoComplete="email" isRequired autoFocus />
            <TextField label="Password" name="password" type="password" autoComplete="current-password" isRequired />
            <Button type="submit" isPending={processing}>
              Sign in
            </Button>
          </>
        )}
      </Form>
    </GuestLayout>
  );
}
