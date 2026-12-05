import { Fragment, type ReactNode } from "react";

/** A placeholder's value when the real thing is an element (a link, a <code>): the message keeps the
 *  whole sentence, `slot()` puts the element where the marker landed. */
export const SLOT = "\u0001";

export function slot(text: string, node: ReactNode): ReactNode {
  const [before, ...rest] = text.split(SLOT);
  return (
    <Fragment>
      {before}
      {rest.length > 0 && node}
      {rest.join(SLOT)}
    </Fragment>
  );
}
