/**
 * Isolated mock IPC handlers for DigaOS SSOT Studio and Hot Bare-Metal Silicon Explorer
 * used exclusively in Playwright E2E and Vitest harnesses (`src/test/mocks/`).
 */

import { DIGAOS_CONFIG, DIGAOS_SSOT_CONTRACT_HASH_STR, type DigaOsConfigSpec } from '@/models/generated/digaos';
import type {
  NdbDdResult,
  NdbLogReplaySummary,
  RollbackReport,
  SiliconBarrierCheck,
  VolatileDiffEntry,
  VolatileDiffReport,
} from '@/services/siliconExplorerService';
import type {
  SsotStudioBundle,
  SsotStudioSaveResult,
  SsotStudioValidationResult,
} from '@/services/ssotStudioService';
import { sha256Hex } from '@/utils/nonceDigest';
import { readBooleanProp, readNumberProp, readStringProp } from '@/utils/typeGuards';
import { verifyAndConsumeMockNonce } from './mockBenchExtensionsHandlers';
import { readMockRequest } from './mockEventBus';

interface UndoMockEntry {
  readonly addr: number;
  readonly before: readonly number[];
  readonly after: readonly number[];
}

function computeFnv1a32NormalizedHex(raw: string): string {
  const bytes = new TextEncoder().encode(raw);
  let hash = 0x811c_9dc5;
  for (const b of bytes) {
    if (b === 0x0d) continue;
    hash = Math.imul(hash ^ b, 0x0100_0193) >>> 0;
  }
  return `0x${hash.toString(16).toUpperCase().padStart(8, '0')}`;
}

const mockStudioState: { config: DigaOsConfigSpec; hashHex: string } = {
  config: DIGAOS_CONFIG,
  hashHex: `0x${DIGAOS_SSOT_CONTRACT_HASH_STR}`,
};

const mockSiliconUndoStack: UndoMockEntry[] = [];

export function resetMockStudioExplorerState(): void {
  mockStudioState.config = DIGAOS_CONFIG;
  mockStudioState.hashHex = `0x${DIGAOS_SSOT_CONTRACT_HASH_STR}`;
  mockSiliconUndoStack.splice(0, mockSiliconUndoStack.length);
}

function checkSafeAddress(addr: number, byteLen: number, accessKind: string): SiliconBarrierCheck {
  const end = addr + Math.max(1, byteLen);
  const normalizedAddrHex = `0x${(addr >>> 0).toString(16).toUpperCase().padStart(8, '0')}`;
  if (
    (addr < 0xc000_1010 && end > 0xc000_100c) ||
    (addr < 0xdc0f_1000 && end > 0xdc0f_0000)
  ) {
    return {
      allowed: false,
      normalizedAddrHex,
      reason: `BLOCKED [LETHAL_MMIO]: ${accessKind} at ${normalizedAddrHex} touches fatal AM34 register (0xC000100C / 0xDC0F0000..0xDC0F0FFF).`,
    };
  }
  if (addr < 0xd400_4010 && end > 0xd400_4000) {
    return {
      allowed: false,
      normalizedAddrHex,
      reason: `BLOCKED [BCU_FAULT_GUARD]: ${accessKind} at ${normalizedAddrHex} overlaps BCU fault site 0xD4004000.`,
    };
  }
  if (accessKind.toLowerCase() === 'write' && addr >= 0x8000_0000 && addr < 0x8800_0000) {
    return {
      allowed: false,
      normalizedAddrHex,
      reason: `BLOCKED [E05_NOR_READONLY]: CS0 NOR Flash write at ${normalizedAddrHex} is permanently blocked.`,
    };
  }
  return {
    allowed: true,
    normalizedAddrHex,
    reason: `SAFE: ${accessKind} access permitted at ${normalizedAddrHex}.`,
  };
}

function validateConfigJson(raw: string): {
  readonly valid: boolean;
  readonly errors: readonly string[];
  readonly parsed?: DigaOsConfigSpec;
  readonly hashHex?: string;
} {
  try {
    const parsed = JSON.parse(raw) as DigaOsConfigSpec;
    if (parsed.prompt !== 'DIGAOS>') {
      return { valid: false, errors: ["DigaOsConfigSpec.prompt must be 'DIGAOS>'."] };
    }
    if (
      !parsed.menus?.length ||
      !parsed.themes?.length ||
      !parsed.power_profiles?.length ||
      !parsed.soc_targets?.length
    ) {
      return {
        valid: false,
        errors: ['DigaOsConfigSpec must define non-empty menus, themes, power_profiles, and soc_targets.'],
      };
    }
    const socVerified = new Map<string, boolean>();
    let primaryCount = 0;
    for (const target of parsed.soc_targets) {
      if (!target.soc_core_id?.trim() || socVerified.has(target.soc_core_id)) {
        return { valid: false, errors: [`Invalid or duplicate soc_core_id '${target.soc_core_id}'.`] };
      }
      if (!target.logic_voltage_mv || target.logic_voltage_mv > 3300) {
        return { valid: false, errors: [`Target '${target.soc_core_id}' exceeds 3300 mV LVTTL invariant.`] };
      }
      if (target.is_primary_executable && !target.mmio_verified) {
        return {
          valid: false,
          errors: [`Target '${target.soc_core_id}' cannot be primary when mmio_verified=false (UNVERIFIED_MMIO).`],
        };
      }
      if (target.is_primary_executable) primaryCount += 1;
      socVerified.set(target.soc_core_id, Boolean(target.mmio_verified));
    }
    if (primaryCount !== 1) {
      return { valid: false, errors: [`DigaOS must declare exactly 1 primary SoC target (found ${primaryCount}).`] };
    }
    for (const prof of parsed.power_profiles) {
      const mmioOk = socVerified.get(prof.soc_core_id);
      if (mmioOk === undefined) {
        return { valid: false, errors: [`Profile '${prof.id}' references unknown soc_core_id '${prof.soc_core_id}'.`] };
      }
      if (!mmioOk && (prof.allowed_mmio_writes?.length ?? 0) > 0) {
        return {
          valid: false,
          errors: [`Profile '${prof.id}' cannot declare MMIO writes on UNVERIFIED_MMIO SoC '${prof.soc_core_id}'.`],
        };
      }
      if (!prof.lethal_mmio_guard || !prof.ipl_ro_guard || !prof.uart_baud || prof.uart_baud <= 0) {
        return { valid: false, errors: [`Profile '${prof.id}' failed safety guard or baud validation.`] };
      }
      for (const rng of prof.allowed_mmio_writes ?? []) {
        const addr = Number.parseInt(String(rng.start).replace(/^0x/i, ''), 16);
        const check = checkSafeAddress(addr, Number(rng.size ?? 4), 'write');
        if (!check.allowed) {
          return { valid: false, errors: [check.reason] };
        }
      }
    }
    const pretty = `${JSON.stringify(parsed, null, 2)}\n`;
    return { valid: true, errors: [], parsed, hashHex: computeFnv1a32NormalizedHex(pretty) };
  } catch (err) {
    return { valid: false, errors: [String(err)] };
  }
}

export function handleMockStudioExplorerCommand(
  cmd: string,
  args?: Record<string, unknown>,
): unknown | undefined {
  const req = readMockRequest(args);
  switch (cmd) {
    case 'ssot_studio_get_bundle': {
      const bundle: SsotStudioBundle = {
        contractHash: Number.parseInt(mockStudioState.hashHex.replace(/^0x/i, ''), 16),
        contractHashHex: mockStudioState.hashHex,
        config: mockStudioState.config,
        rawJson: `${JSON.stringify(mockStudioState.config, null, 2)}\n`,
        configPath: 'profiles/digaos/default_digaos_config.json',
      };
      return bundle;
    }

    case 'ssot_studio_validate_config': {
      const raw = readStringProp(req, 'configJson') ?? '{}';
      const checked = validateConfigJson(raw);
      const effectiveHashHex = checked.hashHex ?? mockStudioState.hashHex;
      const canonicalPayload = checked.parsed
        ? `${JSON.stringify(checked.parsed, null, 2)}\n`
        : raw;
      const res: SsotStudioValidationResult = {
        valid: checked.valid,
        errors: checked.errors,
        contractHash: Number.parseInt(effectiveHashHex.replace(/^0x/i, ''), 16),
        contractHashHex: effectiveHashHex,
        payloadSha256: sha256Hex(canonicalPayload),
      };
      return res;
    }

    case 'ssot_studio_save_custom_config': {
      const raw = readStringProp(req, 'configJson') ?? '{}';
      const checked = validateConfigJson(raw);
      if (!checked.valid || !checked.parsed || !checked.hashHex) {
        throw new Error(checked.errors.join('; '));
      }
      const canonicalPayload = `${JSON.stringify(checked.parsed, null, 2)}\n`;
      verifyAndConsumeMockNonce(
        readStringProp(req, 'nonceId'),
        'profile_promote',
        'digaos_ssot',
        'digaos_ssot',
        sha256Hex(canonicalPayload),
      );
      mockStudioState.config = checked.parsed;
      mockStudioState.hashHex = checked.hashHex;
      const saved: SsotStudioSaveResult = {
        saved: true,
        contractHash: Number.parseInt(mockStudioState.hashHex.replace(/^0x/i, ''), 16),
        contractHashHex: mockStudioState.hashHex,
        updatedPaths: [
          'profiles/digaos/default_digaos_config.json',
          'apps/desktop/src/models/generated/digaos.ts',
          'firmware/digaos/generated/digaos_ssot.h',
          'firmware/digaos/generated/digaos_ssot_tables.c',
        ],
        message: `Saved DigaOS SSOT configuration cleanly (DIGAOS_SSOT_CONTRACT_HASH ${mockStudioState.hashHex}).`,
      };
      return saved;
    }

    case 'silicon_explorer_replay_log': {
      const kind = readStringProp(req, 'logKind') ?? 'volatile_patch';
      if (kind === 'video_osd_diag') {
        const diag: NdbLogReplaySummary = {
          source_name: 'com10_live_video_osd_diag_20261124.log',
          dd_reads: [],
          write_echoes: [],
          bcu_fault: {
            bcberr_hex: '00002102',
            fault_address: 0xd4004000,
            task_dump_count: 57,
          },
          standby_gate_tripped: true,
          standby_gate_reason: 'STANDBY_GATE_STOP: VDD=0.04V < 2.50V (NSW5V=0)',
          main3060np_osd_caveat: null,
          cleaned_preview: 'BCBERR: 00002102 Address: D4004000',
        };
        return diag;
      }
      const vol: NdbLogReplaySummary = {
        source_name: 'com10_live_volatile_patch_20261124.log',
        dd_reads: [
          {
            base_va: 0x570df348,
            words: [0xf0800080, 0x00cbfcf0],
            bytes: [0x80, 0x00, 0xf0, 0xfc, 0xcb],
          },
        ],
        write_echoes: [
          { addr: 0x8800002c, old_value: 0xc0f0, new_value: 0x40f0 },
        ],
        bcu_fault: null,
        standby_gate_tripped: false,
        standby_gate_reason: null,
        main3060np_osd_caveat:
          'MAIN3060NP build limitation: OSD menus still lack Western/Portuguese glyphs because /HDDEX/UDA_M6930_H_JPN_V006 is absent on Brazilian HDDs.',
        cleaned_preview: '570DF348 -> 570DF34A | 8800002C (AIOF_FS0): C0F0 -> 40F0',
      };
      return vol;
    }

    case 'silicon_explorer_validate_address': {
      const addrStr = readStringProp(req, 'addrHex') ?? '0x570DF34A';
      const byteLen = readNumberProp(req, 'byteLen') ?? 2;
      const accessKind = readStringProp(req, 'accessKind') ?? 'write';
      const addr = Number.parseInt(addrStr.replace(/^0x/i, ''), 16);
      return checkSafeAddress(addr, byteLen, accessKind);
    }

    case 'silicon_explorer_apply_volatile_patch': {
      const confirm = readBooleanProp(req, 'confirmVolatile') ?? false;
      if (!confirm) {
        throw new Error('Explicit volatile confirmation required.');
      }
      const addrStr = readStringProp(req, 'addrHex') ?? '0x570DF34A';
      const rawPatchInput = (readStringProp(req, 'patchHex') ?? '40F0').trim().toUpperCase() || '00';
      const patchHex = rawPatchInput.replace(/^0x/i, '').replace(/[\s_]/g, '');
      const cleanPort = (readStringProp(req, 'portName') ?? '').trim().split(/\s+/)[0] ?? '';
      const cleanWidth = (readStringProp(req, 'width') ?? 'bytes').trim().toLowerCase();
      const addr = Number.parseInt(addrStr.replace(/^0x/i, ''), 16);
      const afterBytes: number[] = [];
      for (let i = 0; i < patchHex.length; i += 2) {
        afterBytes.push(Number.parseInt(patchHex.slice(i, i + 2), 16));
      }
      const barrier = checkSafeAddress(addr, afterBytes.length, 'write');
      if (!barrier.allowed) {
        throw new Error(barrier.reason);
      }
      verifyAndConsumeMockNonce(
        readStringProp(req, 'nonceId'),
        'ram_probe',
        barrier.normalizedAddrHex,
        'ndb_volatile_patch',
        `${cleanPort}:${cleanWidth}:${rawPatchInput}`,
      );
      const beforeBytes = afterBytes.map((_, idx) => (idx === 0 ? 0xf0 : 0xfc));
      mockSiliconUndoStack.push({ addr, before: beforeBytes, after: afterBytes });
      const changes: VolatileDiffEntry[] = afterBytes.map((afterVal, idx) => ({
        addr: addr + idx,
        before: beforeBytes[idx] ?? 0,
        after: afterVal,
      }));
      const beforeSnap: NdbDdResult = { base_va: addr & ~3, words: [0xfcf00080], bytes: beforeBytes };
      const afterSnap: NdbDdResult = { base_va: addr & ~3, words: [0x40f00080], bytes: afterBytes };
      const report: VolatileDiffReport = {
        changes,
        before_snapshots: [beforeSnap],
        after_snapshots: [afterSnap],
      };
      return report;
    }

    case 'silicon_explorer_rollback': {
      if (mockSiliconUndoStack.length === 0) {
        throw new Error('No live volatile SDRAM/MMIO patches recorded to rollback in this session.');
      }
      const portName = (readStringProp(req, 'portName') ?? '').trim().split(/\s+/)[0] ?? '';
      verifyAndConsumeMockNonce(
        readStringProp(req, 'nonceId'),
        'ram_probe',
        'ndb_rollback',
        'ndb_rollback',
        portName,
      );
      const popped = mockSiliconUndoStack.splice(0, mockSiliconUndoStack.length);
      const restoredBytes = popped.reduce((sum, entry) => sum + entry.before.length, 0);
      const report: RollbackReport = {
        restored_ops: popped.length,
        restored_bytes: restoredBytes,
        verified_clean: true,
      };
      return report;
    }

    default:
      return undefined;
  }
}
