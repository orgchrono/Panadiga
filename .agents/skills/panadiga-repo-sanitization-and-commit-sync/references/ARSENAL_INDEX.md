# Panadiga Auto-Generated Tool Arsenal Index

> Gerado deterministicamente por `python scripts/generate_tool_arsenal.py --write`. Verifique deriva com `--check`.
> **Arsenal Fingerprint (`SHA-256`):** `0c0df2a99b89bce7b89a0ae4d4b2cf8a342ee8e6a2473cbeb656a534146e932f`

## 1. Resumo Quantitativo

| Categoria | Total | Fonte de Verdade |
| :--- | ---: | :--- |
| Crates Rust Workspace | 11 | `Cargo.toml` |
| Subcomandos `panadiga` CLI | 25 | `crates/panadiga-cli/src/cli/args/mod.rs` |
| Tools MCP Rust | 27 | `crates/panadiga-mcp/src/tools/defs*.rs` |
| Famílias de Resources MCP | 11 | `crates/panadiga-mcp/src/resources.rs` |
| Prompts MCP | 4 | `crates/panadiga-mcp/src/prompts.rs` |
| Comandos IPC Tauri 2 | 131 | `apps/desktop/src-tauri/src/lib.rs` |
| Comandos Sonda `PicoFW` (`P7501`) | 80 | `crates/panadiga-core/src/ssot/hardware_catalog.json` |
| Codecs C11 `PicoFW` | 24 | `firmware/picofw/**/*codec*.c` |
| Módulos `DigaOS` | 22 | `firmware/digaos/` |
| Comandos Shell `DigaOS` | 43 | `firmware/digaos/kernel/digaos_main.c` |
| Scripts Python Operacionais | 65 | `scripts/**/*.py` |
| Scripts Ghidra Jython | 9 | `tools/ghidra/*.py` |
| Skills `.agents/skills/` | 29 | `.agents/skills/*/SKILL.md` |
| Subagentes `.agents/agents/` | 7 | `.agents/agents/*.md` |

## 2. Crates Rust Workspace

| Crate | Caminho |
| :--- | :--- |
| `panadiga-constants` | `crates/panadiga-constants` |
| `panadiga-bench` | `crates/panadiga-bench` |
| `panadiga-vault` | `crates/panadiga-vault` |
| `panadiga-crypto` | `crates/panadiga-crypto` |
| `panadiga-ir` | `crates/panadiga-ir` |
| `panadiga-profiles` | `crates/panadiga-profiles` |
| `panadiga-core` | `crates/panadiga-core` |
| `panadiga-rag` | `crates/panadiga-rag` |
| `panadiga-mcp` | `crates/panadiga-mcp` |
| `panadiga-cli` | `crates/panadiga-cli` |
| `panadiga-desktop` | `apps/desktop/src-tauri` |

## 3. CLI `panadiga` & MCP (`Tools`, `Resources`, `Prompts`)

- **Subcomandos CLI:** `desktop`, `gui`, `interactive`, `nvram`, `hdd`, `frm`, `headers`, `scan`, `manuals`, `pico`, `profiles`, `ssot`, `ghidra`, `rag`, `memory-map`, `verify-artifact`, `gdb-config`, `gdb-bridge`, `mcp`, `unbrick`, `sd`, `dvd`, `session`, `re`, `install-shortcut`
- **MCP Tools:** `panadiga_memory_map`, `panadiga_inspect_hdd`, `panadiga_safety_check`, `panadiga_clean_nvram`, `panadiga_search_manuals`, `panadiga_rag_query`, `panadiga_inspect_frm`, `panadiga_read_hex`, `panadiga_pico_catalog`, `panadiga_ghidra_symbols`, `panadiga_search_code`, `panadiga_search_visuals`, `panadiga_project_status`, `panadiga_hdd_capacity`, `panadiga_nor_dumper_stub`, `panadiga_bgo_unbrick`, `panadiga_main_passthrough`, `panadiga_sd_unbrick_kit`, `panadiga_region_compat`, `panadiga_hdd_flash_inspect`, `panadiga_tbc_appliance_plan`, `panadiga_nor_sector_audit`, `panadiga_eh55_bgo`, `panadiga_davis_probe`, `panadiga_profiles_authorize`, `panadiga_symbol_lookup`, `panadiga_ghidra_atlas`
- **MCP Resources:** `panadiga://invariants`, `panadiga://memory-map`, `panadiga://pinout-p7501-uart`, `panadiga://visual-catalog`, `panadiga://models-catalog`, `panadiga://pico-commands`, `panadiga://ghidra-maps`, `panadiga://forensic-atlas`, `panadiga://profiles/<model>`, `panadiga://symbols/<train_id>/<module>`, `panadiga://docs/<path>`
- **MCP Prompts:** `u99_nvram_triage`, `p7501_uart_diagnostics`, `cddiag_p7501_capture`, `frm_crypto_re`

## 4. Comandos IPC Tauri 2 & Catálogo `PicoFW` (`P7501`)

- **Tauri IPC (`generate_handler!`):** `get_system_overview`, `clean_nvram`, `analyze_flash_dump`, `analyze_live_nvram_bytes`, `clean_nvram_command`, `patch_nvram_command`, `inspect_hdd`, `inspect_hdd_command`, `decode_meihdfs_allocations`, `decode_meihdfs_command`, `extract_partitions`, `extract_hdd_partitions_command`, `analyze_frm`, `analyze_frm_command`, `dump_frm_toc`, `dump_frm_toc_command`, `get_codebook`, `get_frm_codebook_command`, `list_frm_containers_command`, `pack_frm_command`, `unpack_extrhead_command`, `search_manuals`, `search_manuals_command`, `list_service_manuals`, `list_engineering_docs`, `read_engineering_doc`, `decode_engineering_log`, `read_hex_dump`, `get_diga_model_catalog`, `list_pico_serial_ports`, `pico_get_status`, `pico_set_breakin_mode`, `pico_inject_ram_loader`, `pico_first_contact_backup`, `pico_send_serial_command`, `pico_connect_and_test`, `pico_execute_cold_break_in`, `pico_execute_in_circuit_erase`, `pico_switch_to_gdb_mode`, `start_gdb_bridge_command`, `stop_gdb_bridge_command`, `get_gdb_bridge_status_command`, `get_am34_registers_command`, `get_gdb_telemetry_command`, `launch_external_tool_command`, `query_rag_engine`, `get_hardware_ssot_spec`, `pico_parse_diagnostic_output`, `pico_execute_diagnostic`, `pico_start_sc0_bridge`, `pico_send_bridge_input`, `pico_stop_sc0_bridge`, `pico_get_bridge_status`, `pico_capture_nvram_live`, `set_pico_telemetry_stream`, `pico_detect_bootsel_drives`, `pico_trigger_bootsel_reboot`, `pico_flash_firmware`, `list_physical_drives`, `list_hdd_drives`, `list_sd_card_drives`, `unmount_physical_drive`, `format_hdd_meihdfs`, `write_hdd_image`, `restore_hdd_mirrors`, `inspect_hdd_capacity_patch`, `apply_hdd_capacity_patch`, `inspect_unbrick_workbench`, `extract_frm_modules_command`, `patch_bgo_unbrick_command`, `patch_main_passthrough_command`, `prepare_sd_unbrick_kit_command`, `verify_sd_unbrick_media_command`, `inspect_sd_disk_command`, `build_nor_dumper_stub_command`, `run_matshita_boot_emu`, `inject_matshita_atapi_write`, `run_matshita_serial_cmd`, `verify_frm_unlock_command`, `pack_unlock_frm_command`, `inspect_region_calibration_command`, `apply_region_calibration_command`, `harden_sd_unbrick_kit_command`, `inspect_sd_card_targets_command`, `flash_sd_recovery_card_command`, `inspect_optical_burners_command`, `create_dvd_recovery_disc_command`, `list_hardware_profiles_command`, `get_resolved_model_profile_command`, `validate_hardware_profiles_command`, `authorize_profile_capability_command`, `fingerprint_nor_dump_command`, `vault_init_session_command`, `vault_list_sessions_command`, `vault_get_session_command`, `vault_ingest_file_command`, `vault_mark_step_command`, `vault_run_prewrite_emu_gate_command`, `apply_main_tbc_bypasses_command`, `inspect_safe_target_disks_command`, `flash_eh55_hdd_safe_command`, `flash_composed_hdd_safe_command`, `pico_eh55_nor_dump_command`, `pico_eh55_bgo_audit_command`, `pico_eh55_bgo_repair_command`, `pico_panamon1_clean_nvram_command`, `pico_probe_davis_ide_command`, `request_operation_nonce`, `get_bench_snapshot`, `get_runtime_settings`, `save_runtime_settings`, `reset_runtime_settings`, `ssot_studio_get_bundle`, `ssot_studio_validate_config`, `ssot_studio_save_custom_config`, `silicon_explorer_replay_log`, `silicon_explorer_validate_address`, `silicon_explorer_diff_snapshots`, `silicon_explorer_live_snapshot`, `silicon_explorer_apply_volatile_patch`, `silicon_explorer_rollback`, `log_frontend_event`, `install_desktop_shortcut`, `android_cmd`, `ir_catalog_stats`, `ir_search_catalog`, `ir_assemble_codeset`, `ir_import_profile`, `ir_export_irplus`, `ir_prepare_transmission`, `ir_get_verified_macros`

| Comando `PicoFW` | Categoria | Sintaxe | Restrito |
| :--- | :--- | :--- | :--- |
| `PINCHECK` | `electrical` | `PINCHECK` | no |
| `BUSDIAG` | `electrical` | `BUSDIAG` | no |
| `SNIFF` | `electrical` | `SNIFF [ms]` | no |
| `ISOLATE` | `electrical` | `ISOLATE` | no |
| `ENGAGE` | `electrical` | `ENGAGE` | no |
| `RESET` | `electrical` | `RESET` | no |
| `IDENTIFY` | `ocd_flash` | `IDENTIFY [PASSIVE|NORMAL|JIG] [ms]` | no |
| `BREAK_IN` | `ocd_flash` | `BREAK_IN [0..3]` | no |
| `JOB` | `ocd_flash` | `JOB [STATUS|NVRAM_CLEAN CONFIRM|BGO_APPLY CONFIRM|VAULT_BACKUP]` | yes |
| `AUTODETECT` | `ocd_flash` | `AUTODETECT` | no |
| `CFI` | `ocd_flash` | `CFI` | no |
| `FLASH_SIZE` | `ocd_flash` | `FLASH_SIZE [2|4|8|16]` | no |
| `DUMP` | `ocd_flash` | `DUMP <hex_addr> <words>` | no |
| `BOOTCAP` | `uart_fmu` | `BOOTCAP [ms]` | no |
| `UARTMON` | `uart_fmu` | `UARTMON [ms]` | no |
| `JIGBOOT` | `uart_fmu` | `JIGBOOT [ms]` | no |
| `JIGPIN` | `uart_fmu` | `JIGPIN [LOW|HIZ|STATUS]` | no |
| `BAUD` | `uart_fmu` | `BAUD [{{DEFAULT_BAUD_RATE}}|57600|38400|19200|9600]` | no |
| `FRAMING` | `uart_fmu` | `FRAMING [8N1|8E1|8O1]` | no |
| `BAUDSCAN` | `uart_fmu` | `BAUDSCAN [ms] [NORMAL|JIG] [APPLY]` | no |
| `UARTSTREAM` | `uart_fmu` | `UARTSTREAM [ms] [NORMAL|JIG[:ms]|NOPULL]` | no |
| `HEXCAP` | `uart_fmu` | `HEXCAP [ms] [NORMAL|JIG[:ms]|NOPULL]` | no |
| `UARTTXHEX` | `uart_fmu` | `UARTTXHEX <hex> [BRK] [rx_ms]` | no |
| `WAITTX` | `uart_fmu` | `WAITTX <ms> <NORMAL|JIG[:ms]|NOPULL> <trigger> <hex|BRK> [post_ms]` | no |
| `PWRTRACE` | `electrical` | `PWRTRACE [ms] [NORMAL|JIG[:ms]|NOPULL]` | no |
| `BOOTTRACE` | `electrical` | `BOOTTRACE [ms] [NORMAL|JIG[:ms]|NOPULL]` | no |
| `BOOTFOLLOW` | `electrical` | `BOOTFOLLOW [idle_ms]` | no |
| `PIOLOGIC` | `electrical` | `PIOLOGIC [ms] [NORMAL|JIG[:ms]|NOPULL] [khz] [CTRL]` | no |
| `SDSNIFF` | `electrical` | `SDSNIFF [ms] [NORMAL|JIG[:ms]|NOPULL] [LEN:64|512]` | no |
| `JIGSWEEP` | `electrical` | `JIGSWEEP [HOLD|DELAY|PREBOOT] [ms..]` | no |
| `PANARSP` | `uart_fmu` | `PANARSP [ms] [boot] [MAGIC] [WAIT:<trig>] <PROBESEQ|REGS|G|Z0|Z1|MEM:addr,len|XMEM:addr,len|DUMPNOR[:addr[,len]]|PASSTHROUGH|CALL:addr|HEX:..>` | no |
| `DIAGWATCH` | `uart_fmu` | `DIAGWATCH [ms] [NORMAL|JIG[:ms]|NOPULL] [AUTO|BYPASS|READ[:addr[,len]]|WRITE:<addr,val>|FORMAT|DUMP|JUMP:<addr>|ERASE:<nvram_addr>|QUIT|NONE] [RELEASE|HOLD] [WAKE[:ms]]` | no |
| `IRTX` | `uart_fmu` | `IRTX <RED|GREEN|YELLOW|BLUE|POWER|AUDIO|DISPLAY|SERV|ND2|0..9|sub:cmd> [GP6..9|16..22] [repeat]` | no |
| `DRVPANA` | `uart_fmu` | `DRVPANA [ms] [NORMAL|JIG[:ms]|NOPULL] [NOPASS] <cmd...>` | no |
| `BRIDGE` | `uart_fmu` | `BRIDGE [baud] [NORMAL|JIG[:ms]|NOPULL]` | yes |
| `FMUSCAN` | `uart_fmu` | `FMUSCAN [modo]` | no |
| `FMUTEST` | `uart_fmu` | `FMUTEST <hex>` | no |
| `FMUBATCH` | `uart_fmu` | `FMUBATCH [step]` | no |
| `UARTSEND` | `uart_fmu` | `UARTSEND <texto>` | no |
| `UARTPROBE` | `uart_fmu` | `UARTPROBE [0..8]` | no |
| `PING` | `probe` | `PING` | no |
| `STATUS` | `probe` | `STATUS` | no |
| `BANNER` | `probe` | `BANNER` | no |
| `WDT` | `probe` | `WDT` | no |
| `LED` | `probe` | `LED <modo>` | no |
| `BOOTSEL` | `probe` | `BOOTSEL` | yes |
| `SELFTEST` | `probe` | `SELFTEST [LOOPBACK]` | no |
| `TARGET_PROFILE` | `ocd_flash` | `TARGET_PROFILE [DMR-EH55|DMR-ES35V|DMR-EZ485V|DMR-ES10]` | no |
| `VAULT` | `ocd_flash` | `VAULT [STATUS|LIST|DUMP <1..3>|ERASE <1..3> CONFIRM]` | no |
| `BLACKBOX` | `probe` | `BLACKBOX [STATUS|DUMP|SNAP [msg]|CLEAR CONFIRM]` | no |
| `PROBE_CFG` | `probe` | `PROBE_CFG [STATUS|CAL_ADC <gain_ppm> [offset_mv]|RESET CONFIRM]` | no |
| `RECIPE` | `ocd_flash` | `RECIPE [STATUS|LIST|VERIFY]` | no |
| `BGO_INSPECT` | `ocd_flash` | `BGO_INSPECT` | no |
| `EEMUL_INSPECT` | `ocd_flash` | `EEMUL_INSPECT` | no |
| `IRRX` | `electrical` | `IRRX [ms] [GP6..9|16..22]` | no |
| `SERVMACRO` | `electrical` | `SERVMACRO <SERVICE_MODE|SELF_CHECK|OPTICAL_CAL|ERR_HISTORY|RELEASE> [GPn]` | no |
| `MMIO_SNAP` | `ocd_flash` | `MMIO_SNAP [CORE|VIDEO|STORAGE|ALL|DIFF]` | no |
| `PWROSC` | `electrical` | `PWROSC [ms]` | no |
| `TBUSSNIFF` | `uart_fmu` | `TBUSSNIFF [ms]` | no |
| `M0KEEPALIVE` | `uart_fmu` | `M0KEEPALIVE [ON [1000..30000ms]|OFF|STATUS]` | no |
| `I2C_SCAN` | `electrical` | `I2C_SCAN` | no |
| `EEPROM` | `ocd_flash` | `EEPROM <INFO|READ <addr> <off> <len>|WRITE <addr> <off> <hex> CONFIRM>` | no |
| `USBMODE` | `probe` | `USBMODE [SINGLE|DUAL_CDC|STATUS]` | no |
| `BLE` | `probe` | `BLE [STATUS|DISCONNECT]` | no |
| `BLE_NOR_AUTH` | `probe` | `BLE_NOR_AUTH <CONFIRM [1..16]|REVOKE|STATUS>` | yes |
| `NOR_MAP` | `ocd_flash` | `NOR_MAP` | no |
| `FAST_READ` | `ocd_flash` | `FAST_READ <hex_va> <hex_len_mult_100>` | no |
| `FAST_WRITE` | `ocd_flash` | `FAST_WRITE <hex_va> <even_hex_bytes> CONFIRM_UPPER_NOR` | yes |
| `HOTPLUG` | `electrical` | `HOTPLUG [ON|OFF|STATUS]` | no |
| `LIVE_MAP` | `probe` | `LIVE_MAP [PASSIVE|MMIO|NOR|FULL] [ms]` | no |
| `STREAM` | `probe` | `STREAM [STATUS|TEST|RESET]` | no |
| `TRAP` | `ocd_flash` | `TRAP <LIST|CHECK <hex_va> [hex_len] [R|W|E]>` | no |
| `PAYLOAD` | `ocd_flash` | `PAYLOAD <LIST|INFO <name>|VERIFY|RUN <name>>` | no |
| `SECTOR` | `ocd_flash` | `SECTOR <INFO <sa|va>|FIND <sig|hex> [sa0] [sa1]|PATCH <va> <exp> <new> [CONFIRM_UPPER_NOR]>` | yes |
| `CRYPTO` | `probe` | `CRYPTO <SELFTEST|KEYS|DEC <k|hex> <hex>|ENC <k|hex> <hex>|AUTODETECT <hex16>|ADLER32 <stride> <hex>>` | no |
| `DECOMP` | `probe` | `DECOMP <SELFTEST|LZSS <hex>|LZSS_ENC <hex>|ZLIB <hex>|ZLIB_ENC <hex>|RAW <hex>>` | no |
| `GPS` | `probe` | `GPS <CAL|ENV|AUTOCAL <model+suffix>|PATTERNS <va> <len>|ENTROPY <va> <len>|CALLS <va> <len>|RESOLVE <name|va>>` | no |
| `ROUTE` | `probe` | `ROUTE [BOOT|VIDEO|BGO|HDD|NVRAM|UNBRICK]` | no |
| `XRAY` | `probe` | `XRAY [ms|BOOT [ms]|SUMMARY|COLOR <ON|OFF>]` | no |
| `SURG` | `probe` | `SURG <SEARCH|DISASM|ASM|BIT|PATCH|TIMEOUT|HOOK|UNHOOK|PAUSE|CONT|JUMP|STEP|UNDO|REDO|REWIND|LOG|MEIHFS|HDD_PLAN|HDD_UNLOCK> ...` | yes |

## 5. Scripts Python, Ghidra Jython, Skills & Subagentes

- **Scripts Python:** `scripts/bench/boot_harness.py`, `scripts/bench/decoders.py`, `scripts/bench/nor_dumper.py`, `scripts/bench/protocol.py`, `scripts/bench/rsp_dump.py`, `scripts/bench/rsp_frames.py`, `scripts/bench/runner.py`, `scripts/bootstrap_deps.py`, `scripts/bootstrap_host_env.py`, `scripts/build.py`, `scripts/build_cache/disk_guard.py`, `scripts/build_cache/inventory.py`, `scripts/build_cache/steps.py`, `scripts/build_lanes/android.py`, `scripts/build_lanes/android_verify.py`, `scripts/build_lanes/concurrency.py`, `scripts/build_lanes/dag.py`, `scripts/build_lanes/desktop.py`, `scripts/build_lanes/pico.py`, `scripts/dev/cad_primitives.py`, `scripts/dev/generate_schematics_and_cad.py`, `scripts/dev/schematic_sheet.py`, `scripts/firmware_atlas_render.py`, `scripts/generate_firmware_atlas.py`, `scripts/generate_tool_arsenal.py`, `scripts/ipc_kotlin_parity.py`, `scripts/ipc_wire_parity.py`, `scripts/ipc_wire_parity_specs.py`, `scripts/ops/proc.py`, `scripts/ops/toolchain.py`, `scripts/panadiga_cache.py`, `scripts/panadiga_cli_bridge.py`, `scripts/panadiga_ops.py`, `scripts/pico_heartbeat_format.py`, `scripts/pico_heartbeat_guard.py`, `scripts/pico_heartbeat_ops.py`, `scripts/profiles_types.py`, `scripts/repo_sanitize_and_sync.py`, `scripts/reveng/_discovery_common.py`, `scripts/reveng/fleet_decrypt/catalog.py`, `scripts/reveng/fleet_decrypt/discovery.py`, `scripts/reveng/fleet_decrypt/unpacker.py`, `scripts/reveng/fleet_decryptor.py`, `scripts/reveng/fleet_main_builds.py`, `scripts/reveng/frm_train_harvester.py`, `scripts/reveng/ghidra_fleet/drift_smoke.py`, `scripts/reveng/ghidra_fleet/isa_resolver.py`, `scripts/reveng/ghidra_fleet/pyghidra_runner.py`, `scripts/reveng/ghidra_fleet/report_export.py`, `scripts/reveng/ghidra_fleet_orchestrator.py`, `scripts/reveng/ghidra_map_exporter.py`, `scripts/reveng/manual_spec_extractor.py`, `scripts/reveng/mn10300.py`, `scripts/reveng/mn103_traps.py`, `scripts/reveng/nor_intake_analyzer.py`, `scripts/reveng/pana_frm.py`, `scripts/tui.py`, `scripts/tui_plan.py`, `scripts/tui_term.py`, `scripts/validate.py`, `scripts/validate_c11.py`, `scripts/validate_fp_rust.py`, `scripts/validate_gates.py`, `scripts/validate_ssot_and_fp.py`, `scripts/verify_geometry_traps.py`
- **Scripts Ghidra:** `tools/ghidra/ghidra_am34_memory_map.py`, `tools/ghidra/ghidra_auto_unbrick_audit.py`, `tools/ghidra/ghidra_conectar_debugger.py`, `tools/ghidra/ghidra_connect_debugger.py`, `tools/ghidra/ghidra_export_pseudocode_bundle.py`, `tools/ghidra/ghidra_import_symbols_panadiga.py`, `tools/ghidra/ghidra_importar_simbolos_panadiga.py`, `tools/ghidra/ghidra_mn103_fix_decompilation.py`, `tools/ghidra/ghidra_zero_undef_pipeline.py`
- **Skills:** `panadiga-adversarial-and-hallucination-auditor`, `panadiga-anti-trap-geometry-verification`, `panadiga-architecture-and-guardrails`, `panadiga-bench-automation-and-headless`, `panadiga-bench-operations`, `panadiga-contracts-stream-and-journal`, `panadiga-device-onboarding`, `panadiga-emulation-and-patching`, `panadiga-extract-partitions`, `panadiga-firmware-decrypto`, `panadiga-firmware-forensic-atlas`, `panadiga-forensic-archival`, `panadiga-functional-math-and-patterns`, `panadiga-ghidra-workflow`, `panadiga-git-cicd-and-releases`, `panadiga-hardware-forensics`, `panadiga-nvram-unbrick`, `panadiga-opensource-firmware-dev`, `panadiga-pico-flashing`, `panadiga-rag-and-mcp-engineering`, `panadiga-repo-sanitization-and-commit-sync`, `panadiga-rust-backend-dev`, `panadiga-security-and-violation-guards`, `panadiga-skill-authoring`, `panadiga-skill-orchestrator`, `panadiga-subagent-and-research`, `panadiga-technical-documentation`, `panadiga-typescript-frontend-dev`, `panadiga-validate`
- **Subagentes:** `panadiga-architect`, `panadiga-desktop-ui`, `panadiga-firmware-re`, `panadiga-functional-math`, `panadiga-hardware-embedded`, `panadiga-qa-auditor`, `panadiga-storage-forensics`

## 6. Firmware Bare-Metal (`PicoFW C11` & `DigaOS`)

- **Codecs C11 PicoFW:** `firmware/picofw/diag/picofw_boottrace_codec.c`, `firmware/picofw/diag/picofw_hotplug_codec.c`, `firmware/picofw/diag/picofw_i2c_codec.c`, `firmware/picofw/diag/picofw_identify_codec.c`, `firmware/picofw/diag/picofw_ir_codec.c`, `firmware/picofw/diag/picofw_jigsweep_codec.c`, `firmware/picofw/diag/picofw_mmio_snapshot_codec.c`, `firmware/picofw/diag/picofw_piologic_codec.c`, `firmware/picofw/diag/picofw_pwrosc_codec.c`, `firmware/picofw/diag/picofw_sds_codec.c`, `firmware/picofw/diag/picofw_serv_macro_codec.c`, `firmware/picofw/diag/picofw_tbus_codec.c`, `firmware/picofw/flash/picofw_blackbox_codec.c`, `firmware/picofw/flash/picofw_fast_stream_codec.c`, `firmware/picofw/flash/picofw_job_codec.c`, `firmware/picofw/flash/picofw_normap_codec.c`, `firmware/picofw/flash/picofw_probe_cfg_codec.c`, `firmware/picofw/flash/picofw_vault_codec.c`, `firmware/picofw/gdb/gdb_rsp_codec.c`, `firmware/picofw/uart/picofw_diag_watch_codec.c`, `firmware/picofw/uart/picofw_drv_pana_codec.c`, `firmware/picofw/uart/picofw_fmu_codec.c`, `firmware/picofw/uart/picofw_pana_rsp_codec.c`, `firmware/picofw/uart/picofw_uart_codec.c`
- **Módulos DigaOS:** `firmware/digaos/boot/am34_sdram.ld`, `firmware/digaos/boot/crt0_am34.S`, `firmware/digaos/drivers/aiof_video.c`, `firmware/digaos/drivers/avdd_iic_video.c`, `firmware/digaos/drivers/davis_sata.c`, `firmware/digaos/drivers/digaos_drivers.h`, `firmware/digaos/drivers/nor_bgo_ro.c`, `firmware/digaos/drivers/sdcd_sd.c`, `firmware/digaos/drivers/storage_provisioner.c`, `firmware/digaos/drivers/tbus_ic7501.c`, `firmware/digaos/drivers/uart_sc0.c`, `firmware/digaos/hal/am34_mmio.h`, `firmware/digaos/hal/digaos_hw_adapt.c`, `firmware/digaos/hal/digaos_hw_adapt.h`, `firmware/digaos/hal/digaos_soc_stubs.c`, `firmware/digaos/hal/digaos_soc_stubs.h`, `firmware/digaos/kernel/digaos_adapt_cmds.c`, `firmware/digaos/kernel/digaos_adapt_cmds.h`, `firmware/digaos/kernel/digaos_main.c`, `firmware/digaos/kernel/digaos_shell_internal.h`, `firmware/digaos/kernel/digaos_shell_io_cmds.c`, `firmware/digaos/kernel/digaos_shell_video_cmds.c`
- **Comandos Shell DigaOS:** `help`, `root`, `tui`, `vhs`, `status`, `bootmap`, `fpc`, `ntsc`, `palm`, `pal`, `secam`, `tbc on`, `tbc off`, `video br`, `video ec`, `video gpio`, `video probe`, `video status`, `dac on`, `dac off`, `colorbar on`, `colorbar off`, `provision`, `sd`, `bgo`, `ssot`, `menus`, `themes`, `power`, `targets`, `models <arg>`, `models`, `profile <arg>`, `board`, `adapt <arg>`, `adapt`, `wdt`, `sata`, `odd`, `peek <arg>`, `poke16 <arg>`, `poke32 <arg>`, `vfd <arg>`
