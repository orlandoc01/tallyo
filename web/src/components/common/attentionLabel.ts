export function attentionLabel(label: string, attention: boolean) {
  return attention ? `${label}, needs attention` : undefined
}
