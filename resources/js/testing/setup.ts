import '../../css/app.css';

// React Stately's virtualizer reads `process.env` to tell a test run by Node from a browser, which has none: an empty
// one leaves it to lay out the rows as a browser does.
globalThis.process ??= { env: {} } as typeof globalThis.process;
