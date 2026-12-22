interface Props {
  error: {
    status: number;
    message: string;
  };
}

export default function Error({ error }: Props) {
  return (
    <>
      <div className="flex min-h-screen items-center justify-center bg-canvas px-6 text-fg">
        {/* Focused once the page is gone to: see `focusPages`. */}
        <main tabIndex={-1} aria-label={error.message} className="flex items-center gap-4 text-fg-muted outline-none">
          <span className="border-r border-line pr-4 text-lg font-medium text-fg">{error.status}</span>
          <p className="text-sm">{error.message}</p>
        </main>
      </div>
    </>
  );
}
