/** One of the ways a reviewer set up the table of a repository's applications. */
export interface View {
  id: string;
  name: string;
}

/** Where a reviewer's views of the repository are added, and each of them changed. */
export function viewsPath(repositoryId: string) {
  return `/repositories/${repositoryId}/views`;
}
