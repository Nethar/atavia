/** Odpověď `page_preview::response`: bajt „dokument pokračuje“, pak u každé stránky délka a PNG. */
export function splitPages(data: ArrayBuffer): { pages: Uint8Array<ArrayBuffer>[]; more: boolean } {
  const view = new DataView(data);
  const pages: Uint8Array<ArrayBuffer>[] = [];
  let at = 1;
  while (at < data.byteLength) {
    const length = view.getUint32(at, true);
    pages.push(new Uint8Array(data, at + 4, length));
    at += 4 + length;
  }
  return { pages, more: view.getUint8(0) === 1 };
}
