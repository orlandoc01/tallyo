import { useState } from 'react'

interface CoinbaseKey {
  keyName: string
  privateKey: string
}

const MAX_KEY_FILE_BYTES = 64 * 1024
const PEM_HEADERS = ['-----BEGIN EC PRIVATE KEY-----', '-----BEGIN PRIVATE KEY-----']
// Base64 of exactly 32 bytes (seed) or 64 bytes (seed plus public key).
const ED25519_KEY_PATTERN = /^(?:[A-Za-z0-9+/]{43}=|[A-Za-z0-9+/]{86}==)$/
const CHOOSE_KEY_FILE = 'Choose the key file downloaded from Coinbase.'
const TOO_LARGE_ERROR = `That file is too large to be a Coinbase key file. ${CHOOSE_KEY_FILE}`
const UNREADABLE_ERROR = 'That file could not be read. Try again, or paste the two values below.'
const NOT_JSON_ERROR = `That file is not valid JSON. ${CHOOSE_KEY_FILE}`
const MISSING_FIELDS_ERROR = `That file has no API key name or private key. ${CHOOSE_KEY_FILE}`
const UNSUPPORTED_KEY_ERROR = `That file's private key is neither an ECDSA key in PEM form nor an Ed25519 key. ${CHOOSE_KEY_FILE}`

function nonEmptyString(value: unknown) {
  return typeof value === 'string' && value.trim() ? value.trim() : null
}

function isSupportedPrivateKey(privateKey: string) {
  return PEM_HEADERS.some((header) => privateKey.includes(header)) || ED25519_KEY_PATTERN.test(privateKey)
}

function parseCoinbaseKeyFile(text: string): CoinbaseKey | { error: string } {
  let parsed: unknown
  try {
    parsed = JSON.parse(text)
  } catch {
    return { error: NOT_JSON_ERROR }
  }
  const fields: Record<string, unknown> = typeof parsed === 'object' && parsed !== null ? { ...parsed } : {}
  const keyName = nonEmptyString(fields.name) ?? nonEmptyString(fields.id)
  const privateKey = nonEmptyString(fields.privateKey)
  if (!keyName || !privateKey) return { error: MISSING_FIELDS_ERROR }
  if (!isSupportedPrivateKey(privateKey)) return { error: UNSUPPORTED_KEY_ERROR }
  return { keyName, privateKey }
}

// jsdom has no Blob.text(), so the file is read through FileReader.
function readFileText(file: File) {
  return new Promise<string | null>((resolve) => {
    const reader = new FileReader()
    reader.onload = () => resolve(String(reader.result))
    reader.onerror = () => resolve(null)
    reader.readAsText(file)
  })
}

async function readCoinbaseKeyFile(file: File): Promise<CoinbaseKey | { error: string }> {
  if (file.size > MAX_KEY_FILE_BYTES) return { error: TOO_LARGE_ERROR }
  const text = await readFileText(file)
  return text === null ? { error: UNREADABLE_ERROR } : parseCoinbaseKeyFile(text)
}

export function useCoinbaseKeyFields() {
  const [keyName, setKeyName] = useState('')
  const [privateKey, setPrivateKey] = useState('')
  const [filledFromFile, setFilledFromFile] = useState(false)
  const [fileError, setFileError] = useState<string | null>(null)

  async function loadFile(file: File) {
    const result = await readCoinbaseKeyFile(file)
    if ('error' in result) return setFileError(result.error)
    setFileError(null)
    setKeyName(result.keyName)
    setPrivateKey(result.privateKey)
    setFilledFromFile(true)
  }

  function clear() {
    setFileError(null)
    setKeyName('')
    setPrivateKey('')
    setFilledFromFile(false)
  }

  const editing = (setValue: (value: string) => void) => (value: string) => {
    setFileError(null)
    setValue(value)
  }

  const key: CoinbaseKey | null = keyName.trim() && privateKey.trim() ? { keyName: keyName.trim(), privateKey: privateKey.trim() } : null

  return { clear, fileError, filledFromFile, key, keyName, loadFile, privateKey, setKeyName: editing(setKeyName), setPrivateKey: editing(setPrivateKey) }
}
