import { Button } from '../../components/Button';
import { Form } from '../../components/Form';
import { Link } from '../../components/Link';
import { TextField } from '../../components/TextField';
import { AppLayout } from '../../layouts/AppLayout';

export default function Create() {
  return (
    <AppLayout title="Add organization">
      <h1 className="text-2xl font-semibold">Add organization</h1>

      <Form
        action="/organizations"
        method="post"
        className="flex flex-col gap-4 rounded-lg border border-zinc-200 bg-white p-6 dark:border-zinc-800 dark:bg-zinc-900"
      >
        {({ processing }) => (
          <>
            <TextField label="Name" name="name" isRequired autoFocus />
            <TextField label="Description" name="description" multiline />
            <div className="flex items-center gap-3">
              <Button type="submit" isPending={processing}>
                Add organization
              </Button>
              <Link href="/organizations" variant="secondary">
                Cancel
              </Link>
            </div>
          </>
        )}
      </Form>
    </AppLayout>
  );
}
