export interface AuthUser {
  id: string;
  email: string;
  /** Whether they administer the platform, which the header then leads to. */
  is_administrator: boolean;
}

export interface SharedProps {
  [key: string]: unknown;
  name: string;
  /** The language the page is in. */
  locale: string;
  /** What the page is called: the server gives it to each, along with that of the document. */
  title: string;
  /** Whether the page is about applications to a draft repository, which are deleted once it is published. */
  is_test?: boolean;
  auth: {
    user: AuthUser | null;
  };
  /** Which of the user's lists have something in them, and so get a link in the page header. */
  navigation: {
    repositories: boolean;
    applications: boolean;
    /** How many invitations wait for the user to answer them, which the header points out. */
    invitations: { organizations: number; teams: number; applications: number };
  };
}
