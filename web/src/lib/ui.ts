// Class lists of the controls that several components share.

const control =
  "cursor-pointer rounded-md px-3 py-1 text-sm outline-none focus-visible:ring-1 focus-visible:ring-accent disabled:cursor-default disabled:opacity-50";

/** An ordinary button. */
export const button = `${control} border border-line-strong bg-surface hover:bg-sunken`;

/** The one button that does what is to be done next. */
export const primary = `${control} border border-primary bg-primary text-on-primary hover:opacity-90`;

/** A button that throws something away. */
export const danger = `${control} border border-danger bg-danger text-paper hover:opacity-90`;

/** Text that acts like a link. */
export const link = "cursor-pointer rounded hover:underline outline-none focus-visible:ring-1 focus-visible:ring-accent";

export const input =
  "rounded-md border border-line-strong bg-surface px-2 py-1 text-sm outline-none focus-visible:ring-1 focus-visible:ring-accent";
