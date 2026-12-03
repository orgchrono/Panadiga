import { test, expect } from '@playwright/test';
import { installMockIpcBridge, setMockSerialPorts } from './fixtures/mockIpcBridge';
import { enterEngineeringMode } from './fixtures/workbenchHelpers';

test.describe('NVRAM & Spansion S29JL064H Surgical Recovery E2E', () => {
  test.beforeEach(async ({ page }) => {
    await installMockIpcBridge(page);
    await page.goto('/');
    await enterEngineeringMode(page);
    await page.click('button[data-testid="nav-nvram"]');
    await expect(page.locator('[data-testid="app-header"]')).toHaveAttribute('data-view', 'nvram');
  });

  test('renders Spansion NOR Flash specifications and surgical action card', async ({ page }) => {
    await expect(page.getByText('Spansion S29JL064H NOR Flash')).toBeVisible();
    await expect(page.getByText(/NVRAM Status|Status da NVRAM/i)).toBeVisible();
    await expect(page.getByText(/NOR Flash Size|Tamanho da Flash NOR/i)).toBeVisible();
    await expect(page.getByTestId('nvram-capture-live-btn')).toBeVisible();
  });

  test('displays microsector breakdown and telemetry metrics', async ({ page }) => {
    await expect(
      page.getByText(/Physical Topology of 142 Sectors|Topologia Física dos 142 Setores/i),
    ).toBeVisible();
    await expect(page.getByText(/Corrupted Sectors|Setores Corrompidos/i)).toBeVisible();
  });

  test('streams live Pico NVRAM capture into Sector Map and toggles back to disk dump', async ({ page }) => {
    // 1. Disconnected guard: clicking capture without active Pico reports explicit requirement (no silent mock)
    await page.getByTestId('nvram-capture-live-btn').click();
    await expect(
      page.getByText(/No Pico probe connected|Nenhuma sonda Pico conectada/i).first(),
    ).toBeVisible();

    // 2. Attach simulated COM10 USB-CDC probe, navigate to PicoBench, trigger DUMP, and verify reactive NVRAM Sector Map sync
    await setMockSerialPorts(page, ['COM10 (MOCK_RP2040)']);
    await page.click('button[data-testid="nav-picobench"]');
    await expect(
      page.getByLabel(/Select Pico serial port|Selecionar porta serial do Pico/i),
    ).toHaveValue(/COM10/);
    await page.click('[data-testid="pico-tab-ocd_flash"]');
    await page.click('button[data-testid="pico-cmd-run-DUMP"]');
    await expect(page.getByRole('cell', { name: '0x807F0000' }).first()).toBeVisible();

    await page.click('button[data-testid="nav-nvram"]');
    await expect(page.getByTestId('nvram-back-to-disk-btn')).toBeVisible();
    await page.getByTestId('nvram-back-to-disk-btn').click();
    await expect(page.getByTestId('nvram-back-to-disk-btn')).toHaveCount(0);
  });
});
