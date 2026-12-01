// Every page of the /design reference, shared by the accessibility, text-scale and budget checks.
export const FOUNDATION_PAGES = [
  '/design',
  '/design/colours',
  '/design/type',
  '/design/space',
  '/design/icons',
  '/design/school',
];

export const COMPONENT_GROUPS = [
  'brand',
  'actions',
  'inputs',
  'choices',
  'date',
  'branding',
  'attendance',
  'navigation',
  'content',
  'messages',
  'feedback',
  'document',
];

export const ALL_PAGES = [...FOUNDATION_PAGES, ...COMPONENT_GROUPS.map((g) => `/design/components/${g}`)];

/** Adds the palette, typeface and theme switches of a combination to a page path. */
export const withSwitches = (path: string, c: { palette: string; typeface: string; theme: string }) =>
  `${path}?palette=${c.palette}&typeface=${c.typeface}&theme=${c.theme}`;
