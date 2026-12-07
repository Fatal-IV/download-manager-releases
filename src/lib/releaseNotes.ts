/** Release notunu (madde işaretli metin) boş olmayan satırlara ayırır. */
export function noteLines(notes: string): string[] {
  return notes
    .split('\n')
    .map((l) => l.replace(/^\s*[-*]\s+/, '').trim())
    .filter(Boolean)
}
