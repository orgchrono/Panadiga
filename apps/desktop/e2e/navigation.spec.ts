import { test, expect } from '@playwright/test';
import { installMockIpcBridge } from './fixtures/mockIpcBridge';
import { enterEngineeringMode } from './fixtures/workbenchHelpers';

test.describe('Panadiga Desktop Navigation & Layout E2E', () => {
  test.beforeEach(async ({ page }) => {
    await installMockIpcBridge(page, { serialPorts: ['COM10 (MOCK_RP2040)'] });
    await page.goto('/');
    await enterEngineeringMode(page);
    await expect(page.getByText(/Modo Demo|Demonstração/i)).toHaveCount(0);
  });

  test('loads Dashboard View by default with system metrics and 5 domain Sidebar groups', async ({ page }) => {
    await expect(page.locator('[data-testid="app-header"]')).toHaveAttribute('data-view', 'dashboard');
    await expect(page.getByTestId('nav-group-storage')).toBeVisible();
    await expect(page.getByTestId('nav-group-nvram')).toBeVisible();
    await expect(page.getByTestId('nav-group-sdCrypto')).toBeVisible();
    await expect(page.getByTestId('nav-group-picoProbe')).toBeVisible();
    await expect(page.getByTestId('nav-group-forensicsDocs')).toBeVisible();
    await expect(page.getByText('Spansion NOR Flash').first()).toBeVisible();
    await expect(page.getByText(/Head Dump/).first()).toBeVisible();
  });

  test('navigates seamlessly across all workbench modules', async ({ page }) => {
    // 1. Flash & NVRAM Module
    await page.click('button[data-testid="nav-nvram"]');
    await expect(page.locator('[data-testid="app-header"]')).toHaveAttribute('data-view', 'nvram');
    await expect(page.getByText(/Cirurgia|Surgical/).first()).toBeVisible();

    // 2. Armazenamento HD Module
    await page.click('button[data-testid="nav-hdd"]');
    await expect(page.locator('[data-testid="app-header"]')).toHaveAttribute('data-view', 'hdd');

    // 3. Bancada PicoBench Module
    await page.click('button[data-testid="nav-picobench"]');
    await expect(page.locator('[data-testid="app-header"]')).toHaveAttribute('data-view', 'picobench');

    // 4. Criptoanálise FRM Module
    await page.click('button[data-testid="nav-frmcrypto"]');
    await expect(page.locator('[data-testid="app-header"]')).toHaveAttribute('data-view', 'frmcrypto');

    // 5. Manuais & Esquemas Module
    await page.click('button[data-testid="nav-manuals"]');
    await expect(page.locator('[data-testid="app-header"]')).toHaveAttribute('data-view', 'manuals');

    // 6. Inspetor Hexadecimal Module
    await page.click('button[data-testid="nav-hexinspector"]');
    await expect(page.locator('[data-testid="app-header"]')).toHaveAttribute('data-view', 'hexinspector');

    // 7. Centro Unbrick & TBC Passthrough Module
    await page.click('button[data-testid="nav-unbrick"]');
    await expect(page.locator('[data-testid="app-header"]')).toHaveAttribute('data-view', 'unbrick');
    await expect(page.getByText('DIGADIAG.FRM vs PANA__SD.FRM').first()).toBeVisible();
  });

  test('builds SD recovery kit from Centro Unbrick', async ({ page }) => {
    await page.click('button[data-testid="nav-unbrick"]');
    await page.click('button[data-testid="sd-kit-submit-btn"]');
    await expect(page.getByText(/firmware_and_images\/sd_unbrick_kit\/DIGADIAG\.FRM/).first()).toBeVisible();
  });

  test('operates Guided Pipeline Bar, Basic/Advanced mode toggle, Draggable HUD, and Resizable/RangeDnD in HexInspector', async ({ page }) => {
    // 1. Open Draggable HUD Pinout
    await page.getByRole('button', { name: /Pinout HUD|HUD Pinout/i }).click();
    await expect(page.getByText(/P7501 HUD|HUD P7501/i)).toBeVisible();
    await page.getByRole('button', { name: /Close Floating HUD|Fechar HUD Flutuante/i }).click();
    await expect(page.getByText(/P7501 HUD|HUD P7501/i)).toHaveCount(0);

    // 2. Navigate via Pipeline Bar to Hex Inspector and verify ResizableSplitPane + RangeDnD
    await page.click('button[data-testid="nav-hexinspector"]');
    await expect(page.getByRole('separator')).toBeVisible();
    await expect(page.getByText(/LBA \/ Physical Offset Scrubber|Scrubber LBA \/ Offset Físico/i)).toBeVisible();

    // 3. Toggle Express -> Engineering round-trip preserving active NVRAM view cleanly
    await page.click('button:has-text("2. NVRAM U99 Surgery"), button:has-text("2. Cirurgia NVRAM U99")');
    await expect(page.getByText(/Sector Window \(RangeDnD\)|Janela de Setores \(RangeDnD\)/i)).toBeVisible();
    await page.getByRole('button', { name: /Express \(Guided\)|Express \(Guiado\)/i }).click();
    await expect(page.getByTestId('express-shell')).toBeVisible();
    await page.getByTestId('express-to-engineering-btn').click();
    await expect(page.getByTestId('engineering-shell')).toBeVisible();
    await expect(page.locator('[data-testid="app-header"]')).toHaveAttribute('data-view', 'nvram');

    // 4. Open Settings & Accessibility view, toggle High Contrast & Colorblind mode, switch locale, then restore defaults
    await page.click('button[data-testid="nav-settings"]');
    await expect(page.locator('[data-testid="app-header"]')).toHaveAttribute('data-view', 'settings');
    await page.getByRole('button', { name: /High Contrast|Alto Contraste/i }).click();
    await expect(page.locator('html')).toHaveAttribute('data-theme', 'high-contrast');
    await page.getByRole('switch', { name: /Enable colorblind mode|Ativar modo daltônico/i }).click();
    await expect(page.locator('html')).toHaveAttribute('data-colorblind', 'true');
    await page.getByRole('button', { name: 'Português (pt-BR)' }).click();
    await expect(page.getByText('Tema & Acessibilidade Visual')).toBeVisible();
    await page.locator('#rt-baud').selectOption('57600');
    await page.getByTestId('runtime-settings-save-btn').click();
    await expect(
      page.getByText(/Padrões operacionais validados e gravados atomicamente/i).first(),
    ).toBeVisible();
    await page.getByTestId('runtime-settings-reset-btn').click();
    await expect(page.locator('#rt-baud')).toHaveValue('115200');
    await page.getByRole('button', { name: /Restaurar Layout & Padrões/i }).click();
    await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark-lab');
  });

  test('opens MobileSidebarDrawer cleanly on narrow 390x844 mobile viewport', async ({ page }) => {
    await page.setViewportSize({ width: 390, height: 844 });
    const navTrigger = page.getByTestId('header-mobile-nav-btn');
    await expect(navTrigger).toBeVisible();
    await expect(page.getByTestId('workbench-status-bar')).toBeVisible();
    await expect(page.getByTestId('status-toggle-left-dock')).toBeVisible();
    await navTrigger.click();
    await expect(page.getByRole('dialog')).toBeVisible();
    await page.locator('[role="dialog"] button[data-testid="nav-settings"]').click();
    await expect(page.locator('[data-testid="app-header"]')).toHaveAttribute('data-view', 'settings');
  });

  test('opens all 3 retractable docks simultaneously via WorkbenchStatusBar while main remains interactive', async ({ page }) => {
    await page.getByTestId('status-toggle-left-dock').click();
    await page.getByTestId('status-toggle-bottom-dock').click();
    await page.getByTestId('status-toggle-right-dock').click();

    const leftDock = page.getByTestId('left-command-dock');
    const bottomConsole = page.getByTestId('bottom-console-drawer');
    const rightDock = page.getByTestId('right-telemetry-dock');
    const mainArea = page.locator('main');

    await expect(leftDock).toBeVisible();
    await expect(bottomConsole).toBeVisible();
    await expect(rightDock).toBeVisible();
    await expect(mainArea).toBeVisible();
    await expect(rightDock.getByText('P7501 VDD')).toBeVisible();
    await expect(rightDock.getByText('GDB RSP')).toBeVisible();

    await page.click('button[data-testid="nav-picobench"]');
    await expect(page.getByLabel(/Select Pico serial port|Selecionar porta serial do Pico/i)).toHaveValue(/.+/);
    await page.getByTestId('left-dock-cmd-PINCHECK').click();
    await expect(page.getByTestId('right-dock-latest-diagnostic')).toBeVisible();

    await page.click('button[data-testid="nav-nvram"]');
    await expect(page.locator('[data-testid="app-header"]')).toHaveAttribute('data-view', 'nvram');
    await expect(leftDock).toBeVisible();
    await expect(bottomConsole).toBeVisible();
    await expect(rightDock).toBeVisible();
    await expect(page.getByTestId('right-dock-latest-diagnostic')).toBeVisible();
    await expect(mainArea).toBeVisible();
  });

  test('operates ComplianceDialog acknowledgment gate and persists acceptance across reload', async ({ page }) => {
    await page.getByTestId('status-open-compliance-btn').click();
    const dialog = page.getByTestId('compliance-dialog');
    await expect(dialog).toBeVisible();

    const acceptBtn = page.getByTestId('compliance-accept-btn');
    await expect(acceptBtn).toBeDisabled();

    await page.getByTestId('compliance-ack-checkbox').click();
    await expect(acceptBtn).toBeEnabled();
    await acceptBtn.click();

    await expect(dialog).toHaveCount(0);
    const ackAfterAccept = await page.evaluate(() =>
      window.localStorage.getItem('panadiga.workbench.compliance_ack_v1'),
    );
    expect(ackAfterAccept).toBe('accepted');

    await page.reload();
    await expect(page.locator('h1')).toContainText('DIGA SUITE');
    await expect(page.getByTestId('compliance-dialog')).toHaveCount(0);
    const ackAfterReload = await page.evaluate(() =>
      window.localStorage.getItem('panadiga.workbench.compliance_ack_v1'),
    );
    expect(ackAfterReload).toBe('accepted');
  });
});
