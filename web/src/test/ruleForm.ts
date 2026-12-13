import { screen, within } from '@testing-library/react'
import type { UserEvent } from '@testing-library/user-event'

export async function addRuleRow(user: UserEvent, dialog: HTMLElement, menu: 'Add condition' | 'Add change', row: string) {
  await user.click(within(dialog).getByRole('button', { name: menu }))
  await user.click(within(within(dialog).getByRole('dialog', { name: menu })).getByRole('button', { name: new RegExp(`^${row}`) }))
}

export async function retype(user: UserEvent, input: HTMLElement, value: string) {
  await user.clear(input)
  await user.type(input, value)
}

export async function pickCategory(user: UserEvent, dialog: HTMLElement, field: string, search: string, name: RegExp) {
  await user.click(within(dialog).getByRole('button', { name: new RegExp(`^${field}`) }))
  await user.type(screen.getByPlaceholderText(/search categories/i), search)
  await user.click(screen.getByRole('button', { name }))
}
