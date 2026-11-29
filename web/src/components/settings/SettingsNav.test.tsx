import { screen, within } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import { SETTINGS_TABS, type SettingsTabId } from '../../hooks/settingsTabs'
import { renderWithProviders } from '../../test/renderWithProviders'
import { MobileSettingsIndex, SettingsSidebar } from './SettingsNav'

const attentionTabs: ReadonlySet<SettingsTabId> = new Set(['ai-integration'])

function badgedLinks() {
  return within(screen.getByRole('navigation', { name: 'Settings sections' }))
    .getAllByRole('link')
    .filter((link) => within(link).queryByText('!') !== null)
    .map((link) => link.textContent)
}

describe('SettingsNav', () => {
  it('SettingsSidebar badges only the AI Integration tab', () => {
    renderWithProviders(<SettingsSidebar attentionTabs={attentionTabs} tabs={SETTINGS_TABS} />)
    expect(badgedLinks()).toEqual(['AI Integration!'])
    expect(screen.getByRole('link', { name: 'AI Integration, needs attention' })).toHaveAttribute('href', '/settings/ai-integration')
  })

  it('SettingsSidebar renders no badge by default', () => {
    renderWithProviders(<SettingsSidebar tabs={SETTINGS_TABS} />)
    expect(badgedLinks()).toEqual([])
  })

  it('MobileSettingsIndex badges only the AI Integration row', () => {
    renderWithProviders(<MobileSettingsIndex attentionTabs={attentionTabs} tabs={SETTINGS_TABS} />)
    expect(badgedLinks()).toEqual(['AI IntegrationLLM categorization and MCPneeds attention!▶'])
    expect(screen.getByRole('link', { name: 'AI Integration LLM categorization and MCP needs attention' })).toHaveAttribute('href', '/settings/ai-integration')
    expect(screen.getByRole('link', { name: 'General Theme, layout, and owners' })).toBeInTheDocument()
  })
})
