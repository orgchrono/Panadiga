import type { Page } from '@playwright/test';
import { buildSync } from 'esbuild';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const __filename = fileURLToPath(import.meta.url);
const __dirname = dirname(__filename);

let compiledBridgeScript: string | null = null;

function getTestBridgeScript(): string {
  if (!compiledBridgeScript) {
    const entryPoint = resolve(__dirname, '../../src/test/mocks/e2eEntry.ts');
    const tsconfig = resolve(__dirname, '../../tsconfig.json');
    const result = buildSync({
      entryPoints: [entryPoint],
      bundle: true,
      write: false,
      format: 'iife',
      platform: 'browser',
      tsconfig,
      define: {
        'import.meta.env.DEV': 'true',
        'import.meta.env.PROD': 'false',
        'import.meta.env.MODE': '"test"',
      },
    });
    compiledBridgeScript = result.outputFiles[0].text;
  }
  return compiledBridgeScript;
}

export interface MockIpcBridgeOptions {
  readonly serialPorts?: readonly string[];
}

export async function setMockSerialPorts(
  page: Page,
  ports: readonly string[],
): Promise<void> {
  await page.evaluate(nextPorts => {
    Reflect.set(window, '__PANADIGA_E2E_SERIAL_PORTS__', [...nextPorts]);
  }, [...ports]);
}

/**
 * Injects the test-only IPC bridge into the Playwright browser context
 * before any page scripts run, keeping production bundles free of mocks.
 */
export async function installMockIpcBridge(
  page: Page,
  options?: MockIpcBridgeOptions,
): Promise<void> {
  page.on('pageerror', err => {
    throw err;
  });
  if (options?.serialPorts) {
    const initialPorts = [...options.serialPorts];
    await page.addInitScript(ports => {
      Reflect.set(window, '__PANADIGA_E2E_SERIAL_PORTS__', ports);
    }, initialPorts);
  }
  await page.addInitScript({ content: getTestBridgeScript() });
}
