/**
 * Mock IPC handlers for Raspberry Pi Pico P7501 Async UART hardware link, BOOTSEL flashing, and GDB RSP bridge.
 */

import {
  ColdBreakinMode,
  FlashReport,
  InCircuitNvramEraseResult,
  Sc0BridgeDataEvent,
} from '@/models';
import { emitLocalEvent } from '@/services/ipc';
import { parseDiagnosticOutput } from '@/services/diagnosticParser';
import {
  interactivePicoCommandRequiresNonce,
  validateInteractivePicoCommandClient,
} from '@/utils/picoCommandGuard';
import { extractCanonicalPortTarget } from '@/utils/portName';
import { parseSc0BridgeBootModeClient } from '@/utils/sc0BridgeGuard';
import { verifyAndConsumeMockNonce } from './mockBenchExtensionsHandlers';
import { publishMockEvent } from './mockEventBus';
import { simulateMockDiagnostic } from './mockDiagnostics';
import { mockNvramCleanReport, mockPicoDeviceStatus } from './mockData';

import { buildMockPicoStatus, mockPicoState } from './mockPicoFixtures';

export { buildMockPicoStatus };

const SC0_MIN_BAUD_RATE = 1200;
const SC0_MAX_BAUD_RATE = 460_800;

function readNonceId(args?: Record<string, unknown>): string | undefined {
  return (args?.nonceId as string | undefined) ?? (args?.nonce_id as string | undefined);
}

function readRawPort(args?: Record<string, unknown>): string {
  return (args?.portName as string) || (args?.port_name as string) || '';
}

function authorizeInteractiveMockCommand(
  rawCommand: string,
  portName: string,
  domain: 'serial_interactive' | 'pico_diag',
  nonceId: string | undefined,
): string {
  const guard = validateInteractivePicoCommandClient(rawCommand);
  if (!guard.ok) {
    throw new Error(`Blocked Pico command (${guard.reason}): '${guard.head || rawCommand}'`);
  }
  if (interactivePicoCommandRequiresNonce(guard.command)) {
    verifyAndConsumeMockNonce(
      nonceId,
      'nor_write',
      extractCanonicalPortTarget(portName),
      domain,
      guard.command,
    );
  }
  return guard.command;
}

export function handleMockPicoCommand(
  cmd: string,
  args?: Record<string, unknown>
): unknown | undefined {
  switch (cmd) {
    case 'pico_connect_and_test': {
      const portName = (args?.portName as string) || (args?.port_name as string) || 'MOCK_RP2040';
      const isRp2350 = portName.includes('2350');
      mockPicoState.setConnection(true, portName);
      return {
        connected: true,
        port_name: portName,
        baud_rate: 115200,
        vdd_voltage: 3.28,
        target_powered: true,
        firmware_banner: `PANADIGA P7501 ASYNC UART ENGINE v2.0 (${isRp2350 ? 'RP2350' : 'RP2040'}, 520 KB SRAM)`,
        message: `Conectado ao dispositivo em ${portName}. Canal P7501 Async UART (115200 8N1) pronto.`,
      };
    }

    case 'pico_get_status': {
      const argPort = (args?.portName as string) || (args?.port_name as string) || '';
      return buildMockPicoStatus(argPort);
    }

    case 'pico_execute_cold_break_in': {
      const port = extractCanonicalPortTarget(readRawPort(args));
      const mode = (args?.mode as ColdBreakinMode) ?? 2;
      verifyAndConsumeMockNonce(readNonceId(args), 'ram_probe', port, 'cold_break_in', `mode=${mode}`);
      return `BREAK_IN ${mode} OK (${port})`;
    }

    case 'pico_switch_to_gdb_mode': {
      const port = extractCanonicalPortTarget(readRawPort(args));
      verifyAndConsumeMockNonce(readNonceId(args), 'ram_probe', port, 'gdb_mode', port);
      return `GDB mode active on ${port}`;
    }

    case 'pico_set_breakin_mode': {
      const port = extractCanonicalPortTarget(readRawPort(args));
      const mode = (args?.mode as ColdBreakinMode) ?? 2;
      verifyAndConsumeMockNonce(readNonceId(args), 'ram_probe', port, 'breakin_mode', `mode=${mode}`);
      return {
        ...mockPicoDeviceStatus,
        breakin_mode: mode,
      };
    }

    case 'pico_inject_ram_loader': {
      const port = extractCanonicalPortTarget(readRawPort(args));
      verifyAndConsumeMockNonce(readNonceId(args), 'ram_probe', port, 'ram_loader', port);
      const eraseResult: InCircuitNvramEraseResult = {
        success: true,
        elapsed_ms: 1420,
        voltage_before: 3.28,
        voltage_after: 3.27,
        ram_loader_addr: '0x00004000',
        bytes_erased: 65536,
        verification_sha256: '0a394c8e7710bcf1489e3a6a92ecda46e01768494c8fa72722ee20c5c363dc78',
        log_lines: [
          '@P7501_IDENT vdd_mv=3280 nsw5v=1 elec=AWAKE_READY loader="Loader ver0.61" jedec=0x0001227E flash=S29JL064H ipl_crc32=0xA5B6C7D8 hw="VEP79138" tv=PAL/NTSC state=READY model=DMR-EH55 tier=VERIFIED_BANNER caps=0x07 ssot=1234ABCD',
          'Pre-Erase Live Backup: Saved nvram_live_backup.bin (0x807F0000) & sram_secrets.bin (0x00000000).',
          '@PROG step=1/3 msg=READ_TARGET_NVRAM',
          '@PROG step=2/3 msg=WRITE_P2_VAULT_SLOT_1',
          'Executing atomic JOB NVRAM_CLEAN CONFIRM...',
          'Spansion Flash Command 0xAA->0x55->0x80 Sector Erase SA134..SA141 issued.',
          'Polling Spansion RY/BY# (DQ7 Data Polling)... Complete in 840ms.',
          'Verifying 65,536 bytes read back as 0xFF: 100% FACTORY VIRGIN STATE.',
          'Releasing XRESET. DMR-EH55 now boots clean with U99 eliminated!',
        ],
      };
      return eraseResult;
    }

    case 'pico_send_serial_command': {
      const rawCmd = (args?.command as string) || '';
      const port = ((args?.portName as string) || (args?.port_name as string) || '').trim();
      const cmdStr = authorizeInteractiveMockCommand(
        rawCmd,
        port,
        'serial_interactive',
        (args?.nonceId as string | undefined) ?? (args?.nonce_id as string | undefined),
      );
      if (cmdStr === 'STATUS' || cmdStr === 'VDD') {
        return 'VDD=3.28V | UART=115200-8N1 | MODE=P7501 | LEGACY_OCD=STANDBY';
      }
      if (cmdStr === 'RESET') {
        return 'D_RESET pulsed low for 10ms. Target reset asserted.';
      }
      if (cmdStr === 'ADC') {
        return 'ADC0 Raw: 4072 (3.281 V). Rail within tolerance (+-5%).';
      }
      if (cmdStr === 'GDB') {
        return 'GDB Remote Serial Protocol mode active.';
      }
      if (cmdStr === 'ISOLATE' || cmdStr.startsWith('ISOLATE ')) {
        return 'ISOLATE: OK (all P7501 pins Hi-Z)\n@P7501_RES cmd=ISOLATE status=OK';
      }
      if (cmdStr === 'FAULTACK') {
        return 'FAULTACK: OK\n@P7501_RES cmd=FAULTACK status=OK';
      }
      if (cmdStr === 'IDENTIFY' || cmdStr === 'AUTOPROBE') {
        return '@P7501_IDENT vdd_mv=3280 nsw5v=1 elec=AWAKE_READY loader="Loader ver0.61" jedec=0x0001227E flash=S29JL064H ipl_crc32=0xA5B6C7D8 hw="VEP79138" tv=PAL/NTSC state=READY model=DMR-EH55 tier=VERIFIED_BANNER caps=0x07 ssot=1234ABCD\nIDENTIFY: OK';
      }
      return `ACK: ${cmdStr} (Instrução executada no PIO0 @ 0x00004000)`;
    }

    case 'list_pico_serial_ports': {
      // In real runtime, the backend provides actual COM ports.
      // Returning an empty list by default forces Vitest/UI checks to stay fail-closed unless an E2E spec mounts a mock probe.
      if (typeof window !== 'undefined') {
        const override: unknown = Reflect.get(window, '__PANADIGA_E2E_SERIAL_PORTS__');
        if (Array.isArray(override)) {
          return override.filter((entry): entry is string => typeof entry === 'string');
        }
      }
      return [];
    }

    case 'start_gdb_bridge_command': {
      const rawPort = readRawPort(args);
      const listenAddr =
        ((args?.listenAddr as string) || (args?.listen_addr as string) || '127.0.0.1:3333').trim();
      verifyAndConsumeMockNonce(
        readNonceId(args),
        'ram_probe',
        extractCanonicalPortTarget(rawPort),
        'gdb_bridge',
        listenAddr,
      );
      return {
        running: true,
        port_name: rawPort || 'MOCK_RP2040',
        listen_addr: listenAddr,
        connected_clients: 0,
        last_event: `Ouvindo conexões GDB em ${listenAddr}`,
      };
    }

    case 'stop_gdb_bridge_command':
      return {
        running: false,
        port_name: '',
        listen_addr: '127.0.0.1:3333',
        connected_clients: 0,
        last_event: 'Servidor GDB finalizado',
      };

    case 'get_gdb_bridge_status_command':
      return {
        running: false,
        port_name: 'MOCK_RP2040',
        listen_addr: '127.0.0.1:3333',
        connected_clients: 0,
        last_event: 'Servidor GDB offline',
      };

    case 'get_am34_registers_command':
      return {
        d: [0x00000000, 0x00000000, 0x00000000, 0x00000000],
        a: [0x00000000, 0x00000000, 0x00000000, 0x0003FFF0],
        mdr: 0x00000000,
        psw: 0x00000100,
        pc: 0x80000000,
        sp: 0x0003FFF0,
        is_halted: true,
      };

    case 'get_gdb_telemetry_command': {
      const baseTime = Date.now();
      return [
        {
          timestamp_ms: baseTime - 500,
          direction: 'INBOUND',
          command_type: 'qSupported',
          raw_packet: '$qSupported:multiprocess+;swbreak+#df',
          checksum_valid: true,
        },
        {
          timestamp_ms: baseTime - 400,
          direction: 'OUTBOUND',
          command_type: 'RspPayload',
          raw_packet: '$PacketSize=1000;qXfer:features:read+#d7',
          checksum_valid: true,
        },
        {
          timestamp_ms: baseTime - 300,
          direction: 'INBOUND',
          command_type: 'HaltReason',
          raw_packet: '$?#3f',
          checksum_valid: true,
        },
        {
          timestamp_ms: baseTime - 200,
          direction: 'OUTBOUND',
          command_type: 'RspPayload',
          raw_packet: '$S05#b8',
          checksum_valid: true,
        },
        {
          timestamp_ms: baseTime - 100,
          direction: 'INBOUND',
          command_type: 'ReadRegs',
          raw_packet: '$g#67',
          checksum_valid: true,
        },
      ];
    }

    case 'pico_first_contact_backup':
      return {
        success: true,
        detected_model: 'DMR-EH55 (8MB NOR Flash | EEMUL 0x807F0000)',
        nvram_bytes: 65536,
        nvram_sha256: '0a394c8e7710bcf1489e3a6a92ecda46e01768494c8fa72722ee20c5c363dc78',
        double_read_verified: true,
        sram_bytes: 32768,
        ipl_bytes: 131072,
        log_lines: [
          'Handshake Mode 2 OK: Matsushita AM34 core halted @ 0x80000000',
          'Autodetected Model: DMR-EH55 (8MB Top-Boot Spansion S29JL064H)',
          'Double-Read NVRAM @ 0x807F0000 (64KB): Hash matches (verified zero cable error)',
          'Dumped SRAM secret keys @ 0x00000000 (32KB)',
          'First-contact safety backup complete. Target ready for surgical operations.',
        ],
      };

    case 'pico_detect_bootsel_drives':
      return mockPicoState.isBootselDetected() ? ['D:\\ (RPI-RP2)'] : [];

    case 'pico_trigger_bootsel_reboot': {
      const port = extractCanonicalPortTarget(readRawPort(args));
      verifyAndConsumeMockNonce(readNonceId(args), 'nor_write', port, 'bootsel_reboot', port);
      mockPicoState.setBootselDetected(true);
      mockPicoState.setConnection(false);
      return 'Dispositivo reiniciado em modo BOOTSEL';
    }

    case 'pico_flash_firmware': {
      const targetFamily =
        ((args?.targetFamily as string) || (args?.target_family as string) || '').trim() || 'auto';
      verifyAndConsumeMockNonce(
        (args?.nonceId as string | undefined) ?? (args?.nonce_id as string | undefined),
        'nor_write',
        targetFamily,
        'pico_uf2',
        targetFamily,
      );
      mockPicoState.setBootselDetected(false);
      const report: FlashReport = {
        success: true,
        target_drive: 'D:\\',
        board_family: 'Raspberry Pi Pico (RP2040)',
        uf2_size_bytes: 119296,
        blocks_written: 233,
        sha256_hash: 'e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855',
        message:
          'Firmware panasonic_p7501_uart_unified.uf2 (P7501 Async UART 115200 8N1) gravado com sucesso no drive BOOTSEL.',
      };
      return report;
    }

    case 'pico_execute_diagnostic': {
      const commandId = (args?.commandId as string) || (args?.command_id as string) || 'STATUS';
      const arg = (args?.arg as string | undefined) ?? undefined;
      const port = ((args?.portName as string) || (args?.port_name as string) || '').trim();
      const rawCmd = arg?.trim() ? `${commandId.trim()} ${arg.trim()}` : commandId.trim();
      authorizeInteractiveMockCommand(
        rawCmd,
        port,
        'pico_diag',
        (args?.nonceId as string | undefined) ?? (args?.nonce_id as string | undefined),
      );
      const result = simulateMockDiagnostic(commandId, arg);
      emitLocalEvent('pico://diagnostic-result', result);
      emitLocalEvent('pico://serial-log', {
        id: `rx-${Date.now()}`,
        timestamp: new Date().toLocaleTimeString('pt-BR', { hour12: false }),
        source: 'PICO',
        level: result.success ? 'rx' : 'error',
        message: result.summary,
      });
      return result;
    }

    case 'pico_capture_nvram_live': {
      const baseAddr = (args?.baseAddr as number) ?? 0x807f0000;
      const wordCount = (args?.wordCount as number) ?? 16384;
      const evt = {
        source: 'USB_CDC',
        port: (args?.portName as string) || mockPicoState.getPort() || 'MOCK_RP2040',
        base_bus_address: `0x${baseAddr.toString(16).toUpperCase().padStart(8, '0')}`,
        captured_bytes: wordCount * 4,
        captured_at: new Date().toLocaleTimeString('pt-BR', { hour12: false }),
        report: mockNvramCleanReport,
      };
      emitLocalEvent('pico://nvram-live-capture', evt);
      return evt;
    }

    case 'analyze_live_nvram_bytes': {
      const bytes = Array.isArray(args?.bytes) ? (args?.bytes as number[]) : [];
      return {
        ...mockNvramCleanReport,
        input_file: (args?.sourceLabel as string) || 'Live Pico P7501 / OCD Capture',
        nvram_non_ff_bytes: bytes.filter(b => b !== 0xff).length || mockNvramCleanReport.nvram_non_ff_bytes,
      };
    }

    case 'set_pico_telemetry_stream':
      return Boolean(args?.active ?? true);

    case 'pico_start_sc0_bridge': {
      const rawPort = readRawPort(args);
      const rawBaud = Number(args?.baudRate ?? args?.baud_rate ?? 115200);
      const baudRate = Math.min(SC0_MAX_BAUD_RATE, Math.max(SC0_MIN_BAUD_RATE, rawBaud));
      const rawBootMode = String(args?.bootMode ?? args?.boot_mode ?? 'JIG:350');
      const parsedMode = parseSc0BridgeBootModeClient(rawBootMode);
      if (!parsedMode.ok) {
        throw new Error(`bootMode SC0 Bridge inválido (${parsedMode.reason}): '${rawBootMode}'`);
      }
      verifyAndConsumeMockNonce(
        readNonceId(args),
        'ram_probe',
        extractCanonicalPortTarget(rawPort),
        'sc0_bridge',
        `${baudRate}:${parsedMode.normalizedMode}`,
      );
      const displayPort = rawPort || 'MOCK_RP2040';
      const status = mockPicoState.startBridge(displayPort, baudRate, parsedMode.normalizedMode);
      const evt: Sc0BridgeDataEvent = {
        stream: 'rx',
        text: `[BRIDGE] USB CDC <-> P7501 SC0 ${baudRate} 8N1 active (exit: '~~~').`,
        hex: '5B 42 52 49 44 47 45 5D',
        bytes: [0x5b, 0x42, 0x52, 0x49, 0x44, 0x47, 0x45, 0x5d],
        timestamp: new Date().toLocaleTimeString('pt-BR', { hour12: false }),
      };
      publishMockEvent('pico://bridge-data', evt);
      return status;
    }

    case 'pico_send_bridge_input': {
      const mode = String(args?.inputMode ?? args?.input_mode ?? 'line');
      const payload = String(args?.payload ?? '');
      const bridgeGate = mockPicoState.consumeBridgeTx(mode, payload);
      if (!bridgeGate.allowed) {
        throw new Error(bridgeGate.reason);
      }
      const stamp = new Date().toLocaleTimeString('pt-BR', { hour12: false });
      mockPicoState.recordBridgeExchange(payload.length, 8, `TX ${mode}: ${payload}`);
      publishMockEvent<Sc0BridgeDataEvent>('pico://bridge-data', {
        stream: 'tx',
        text: `[${mode.toUpperCase()}] ${payload}`,
        hex: mode === 'hex' ? payload.toUpperCase() : '54 58',
        bytes: [],
        timestamp: stamp,
      });
      const replyText =
        mode === 'rsp' || payload.includes('15') || payload.startsWith('$')
          ? '+$OK#9A'
          : `${payload.trim()} OK`;
      publishMockEvent<Sc0BridgeDataEvent>('pico://bridge-data', {
        stream: 'rx',
        text: replyText,
        hex: '2B 24 4F 4B 23 39 41',
        bytes: [0x2b, 0x24, 0x4f, 0x4b, 0x23, 0x39, 0x41],
        timestamp: stamp,
      });
      return Math.max(1, payload.length);
    }

    case 'pico_stop_sc0_bridge': {
      const status = mockPicoState.stopBridge();
      publishMockEvent<Sc0BridgeDataEvent>('pico://bridge-data', {
        stream: 'sys',
        text: 'BRIDGE: OK (~~~)',
        hex: '7E 7E 7E',
        bytes: [0x7e, 0x7e, 0x7e],
        timestamp: new Date().toLocaleTimeString('pt-BR', { hour12: false }),
      });
      return status;
    }

    case 'pico_get_bridge_status':
      return mockPicoState.getBridgeStatus();

    case 'pico_parse_diagnostic_output': {
      const commandId = (args?.commandId as string) || (args?.command_id as string) || 'STATUS';
      const rawCommand = (args?.rawCommand as string) || (args?.raw_command as string) || commandId;
      const rawOutput = (args?.rawOutput as string) || (args?.raw_output as string) || '';
      const elapsedMs = Number(args?.elapsedMs ?? args?.elapsed_ms ?? 0);
      return parseDiagnosticOutput(commandId, rawCommand, rawOutput, elapsedMs);
    }

    default:
      return undefined;
  }
}
