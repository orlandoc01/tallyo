export function splitCSV(value: string) {
  return value.split(',').map((part) => part.trim()).filter(Boolean)
}

export function nullIfBlank(value: string) {
  return value.trim() === '' ? null : value.trim()
}

export type NumberRange = { min: number; max: number; step?: number }

export function numberInRange(value: string, { min, max, step = 1 }: NumberRange) {
  const parsed = Number(value)
  return value.trim() !== '' && Number.isFinite(parsed) && parsed >= min && parsed <= max && (!Number.isInteger(step) || Number.isInteger(parsed))
}
