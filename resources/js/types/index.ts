export interface AuthUser {
  id: string;
  email: string;
}

export interface SharedProps {
  [key: string]: unknown;
  name: string;
  status: string | null;
  auth: {
    user: AuthUser | null;
  };
  /** Which of the user's lists have something in them, and so get a link in the page header. */
  navigation: {
    repositories: boolean;
    applications: boolean;
  };
}
