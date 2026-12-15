// Order of the requests whose last one wins. The shell handles commands in
// any order: each such request says its place.

/** Place of a request, as the shell reads it (RequestDto). */
export interface RequestOrder {
  /** Tells this page from one opened before, whose numbers start again. */
  page: number;
  number: number;
}

const page = Date.now();
let last = 0;

/** Place of a request made now, after every other one. */
export const nextRequest = (): RequestOrder => ({ page, number: ++last });
