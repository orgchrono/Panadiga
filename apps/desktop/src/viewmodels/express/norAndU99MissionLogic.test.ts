import { describe, expect, it, vi, beforeEach } from 'vitest';
import * as storageCryptoService from '@/services/storageCryptoService';
import * as pipelineService from '@/services/pipelineService';
import * as benchStreamService from '@/services/benchStreamService';
import { runNorRepairMission } from './norAndU99MissionLogic';

describe('norAndU99MissionLogic A6 guards', () => {
  beforeEach(() => {
    vi.restoreAllMocks();
  });

  it('refuses falling back to Pico dump outputPath when norSourceMode is local and no local file is set', async () => {
    await expect(
      runNorRepairMission({
        liveUpperNor: false,
        norSourceMode: 'local',
        portName: 'COM10',
        localNorPath: '   ',
        norAuditNvram: null,
        norDumpReport: {
          outputPath: 'backups/pico_live_only.bin',
          startVaHex: '0x80000000',
          totalLen: 8_388_608,
          sha256: 'abc',
          slices: [],
        },
        onNvramUpdated: vi.fn(),
        onBgoUpdated: vi.fn(),
        onResult: vi.fn(),
        showToast: vi.fn(),
      }),
    ).rejects.toThrow(/NOR/i);
  });

  it('does not short-circuit liveUpperNor repair with offline cleanNvramSurgical', async () => {
    const cleanSpy = vi.spyOn(storageCryptoService, 'cleanNvramSurgical');
    vi.spyOn(benchStreamService, 'requestLiveBgoNonce').mockResolvedValue({
      nonce_id: 'n_1',
      op_kind: 'nor_write',
      target: 'SA26..SA70',
      input_sha256: 'live',
      ssot_contract_hash: '8B6162D3',
      issued_at_ms: 0,
      expires_at_ms: 1000,
    });
    const repairSpy = vi.spyOn(pipelineService, 'picoEh55BgoRepair').mockResolvedValue({
      dryRunOnly: false,
      sa0ToSa3LockedE05: true,
      outPlanPath: 'unbrick_out/bgo_repair_plan.json',
      cowOutPath: null,
      liveReport: null,
      plan: {
        bgo_window_start_va: 0x801a_0000,
        bgo_window_end_va: 0x8047_0000,
        target_sectors: [],
        source_nor_sha256: 'abc',
        source_bgo_sha256: 'def',
        expected_post_sha256: 'deadbeef',
        expected_post_nor_sha256: 'deadbeef',
        missing_f2_ids: [],
        assigned_spare_sas: [],
        erased_sas: [],
        total_write_bytes: 0,
        ops: [],
        post_audit: {
          healthy: true,
          total_sectors: 45,
          p1_active_count: 1,
          p1_migrating_count: 0,
          p2_present_ids: [],
          p2_missing_ids: [],
          spare_sas: [],
          corrupt_sas: [],
          active_l2p_pages: 1024,
          l2p_tag_mismatches: 0,
          fat_mirror_mismatches: 0,
          nfrom_file_count: 12,
          ifodev2_model: null,
          sectors: [],
        },
      },
    });
    const onResult = vi.fn();

    await runNorRepairMission({
      liveUpperNor: true,
      norSourceMode: 'pico',
      portName: 'COM10',
      norAuditNvram: {
        input_file: 'backups/pico_live_only.bin',
        output_file: '',
        backup_file: '',
        original_md5: '',
        original_sha256: '',
        clean_md5: '',
        clean_sha256: '',
        total_flash_bytes: 8_388_608,
        nvram_offset_start: 0x7f_0000,
        nvram_offset_end: 0x80_0000,
        nvram_non_ff_bytes: 64,
        nvram_non_zero_bytes: 64,
        microsectors: [],
        bootloader_immutable: true,
      },
      norDumpReport: null,
      onNvramUpdated: vi.fn(),
      onBgoUpdated: vi.fn(),
      onResult,
      showToast: vi.fn(),
    });

    expect(cleanSpy).not.toHaveBeenCalled();
    expect(repairSpy).toHaveBeenCalledWith(expect.objectContaining({ dryRunOnly: false, portName: 'COM10' }));
    expect(onResult).toHaveBeenCalledWith(expect.objectContaining({ mode: 'bgo_live' }));
  });
});
