/** 探すときに比べる形。大文字と小文字、全角と半角、macOS のフォルダ名で分かれている濁点（か + ゛）を、同じとみなす。 */
export const plain = (text: string) => text.normalize('NFKC').toLowerCase();
