import { Button } from '../../components/Button';
import { Form } from '../../components/Form';
import { Link } from '../../components/Link';
import { TextField } from '../../components/TextField';
import { GuestLayout } from '../../layouts/GuestLayout';

export default function Create() {
  return (
    <GuestLayout
      title="Create your account"
      footer={
        <>
          Already have an account? <Link href="/signin">Sign in</Link>
        </>
      }
    >
      <Form action="/signup" method="post" className="flex flex-col gap-4">
        {({ processing }) => (
          <>
            <TextField label="Email" name="email" type="email" autoComplete="email" isRequired autoFocus />
            <TextField
              label="Password"
              name="password"
              type="password"
              autoComplete="new-password"
              description="At least 8 characters."
              isRequired
            />
            <Button type="submit" isPending={processing}>
              Sign up
            </Button>
          </>
        )}
      </Form>
    </GuestLayout>
  );
}
