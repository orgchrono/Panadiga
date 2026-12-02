> 🌐 **Idioma / Language:** **Português (BR) & English (US)** · [Portal `docs/INDEX.md`](./INDEX.md) · [Status & Diátaxis `docs/STATUS.md`](./STATUS.md) · [Evidence Ledger (`ledger.json`)](./evidence/ledger.json) · [Histórico EH55 (PT-BR)](./pt-BR/HISTORICO_UNBRICK_EH55_BGO_CH1_DAVIS_E_REGIAO.md) · [Historical Dossier (EN-US)](./en-US/EH55_UNBRICK_BREAKTHROUGH_BGO_CH1_DAVIS_AND_REGION.md)

# Checklist Físico de Pendências para o Retorno do Equipamento à Bancada
# Live Hardware Return Bench Validation Checklist (Panasonic DMR-EH55 / VEP79138)

> **Estado Atual / Current Status:** Fonte chaveada (SMPS) em manutenção externa. Nenhuma porta serial (`COM*` / `/dev/ttyACM*`) deve ser sondada nem nenhum comando ativo deve ser disparado até concluir integralmente o **Bloco 0**.
> Switching PSU (SMPS) is currently in external maintenance. Do NOT probe live serial ports (`COM*` / `/dev/ttyACM*`) or run active commands until **Block 0** passes completely.

---

## Bloco 0 — Pré-Voo Elétrico Obrigatório no Retorno da Fonte / Block 0 — Mandatory Electrical Pre-Flight

Antes de conectar cabo UART `P7501` (`TO JIGU`), iniciar `BOOTTRACE` ou rodar qualquer automação:
Before connecting the `P7501` UART probe, running `BOOTTRACE`, or launching automation:

1. **Isolamento Galvânico & Aterramento / Galvanic Isolation & Grounding:**
   - Utilizar isolador USB galvânico **ADuM3160** entre o host PC e o Raspberry Pi Pico/Pico 2; nunca alimentar o Pico pelo conector `P7501` (`SW_UART` Pin 1 é sense/boot `< 10 mA`).
   - Confirmar ausência de fuga AC dos capacitores Y da SMPS (`60–110 VAC` antes do isolamento) com multímetro antes de plugar GND comum em `VEP79138`.
2. **Invariantes Físicas `P7501` (`115200 8N1`, 3.3V LVTTL):**
   - Pino 5 (`NSW5V` / `GP3`, ~`5.15V` upstream via `D7510`, ~`3.29V` em repouso): **SEMPRE `Hi-Z Input` sem pull-up/pull-down** (nunca dirigir push-pull).
   - Pino 2 (`XRESET` / `GP5`): exclusivamente **Open-Drain** (`SIO` input ao soltar).
   - Nunca acessar `0xC000100C` (MMIO letal) nem `0xDC0F0000..0xDC0F000F` (SYSCON lockup); manter IPL Layer 1 `SA0..SA10` (`256 KiB`: `0x80000000..0x8003FFFF`) em leitura estrita permanente (`E05`).
3. **Portão Único de Standby / Single `STATUS` Standby Gate:**
   - Executar **exatamente 1 comando `STATUS`** (ou `PING` + `STATUS` passivo).
   - Condição obrigatória de passagem: `VDD >= 2.50V`, `NSW5V=1` (`HIGH`), `fault_latch=0` e estado diferente de `STANDBY (P-OFF)`.
   - Se detectar `NSW5V=0`, `VDD < 2.50V`, `fault_latch=1` ou `STANDBY (P-OFF)` (mesmo com VFD frontal exibindo `LD FVU`/`PLEASE WAIT` congelado): **PARAR IMEDIATAMENTE**, enviar apenas `ISOLATE`, registrar leitura e aguardar intervenção física no botão Power/SMPS.

---

## Pendência #1 — Kit SD Hardened de 58 Sítios `M6930LB` (`EV-20261125-012`) & Ciclo `"BYE"`

- **Objetivo / Goal:** Validar em placa real `VEP79138` o kit `sd_unbrick_kit_m6930lb_br/PANA__SD.FRM` (`7,181,576 B`, SHA-256 `275B743BDED23DC8377884E9E04C05CBCE44BF983D9790F25AFCC870E7E9CE3D`, variantes `ntscj` / `palm` / `pal`) gerado no modelo `Mn103Vm` com 58 sítios SSOT.
- **Passos de Bancada / Bench Steps:**
  1. Verificar via `panadiga` / Express Missão 1 que o cartão SDSC FAT16 está íntegro (`verify-sd --audit-profile hardened` PASS) e confirmar backup prévio da Flash NOR `IC5001` (`S29JL064H`, `8 MiB`).
  2. Executar Boot 1 (`FVU`) $\rightarrow$ Boot 2+ (`[HDD_AUTOBOOT]` stamp `0x504395FC`) sem remover o cartão SDSC.
  3. Confirmar por captura passiva `P7501` que:
     - `AVDD_DACOUT1` é programado para **`0x0DDF`** (habilitando os 6 DACs analógicos, superando quadro preto).
     - `IC3001 BH7629KS2` recebe a sequência 6 bytes **`10 08 07 63 C0 30`** via **`IIC5` 5V (`0xD8400000`, `0x90`)** (sem quadro preto S-Video/CVBS na placa de captura).
     - `[POWER]` aciona desligamento instantâneo `"BYE"` (`[0x81, 0x00, 0x01]` -> `NSW5V=0` real em < 5 s, sem travamento `"PLEASE WAIT"` de ~90 s).
     - `[CH UP]+[CH DOWN]` não cai no bloqueio EU `ATP_START` `"SETUP"` $\rightarrow$ `"1"` piscando.

---

## Pendência #2 — Vídeo Analógico `PAL-M` / `NTSC`, `IC3001` (`0x90/0x92` vs `0x94`) & `Stage15DigadiagTbc`

- **Objetivo / Goal:** Validar sinal analógico real (TV NTSC / TV PAL-M Brasil / VHS TBC passthrough sem drive óptico).
- **Passos de Bancada / Bench Steps:**
  1. Confirmar saída de vídeo ativa (`CVBS` e `S-Video Y/C`) em padrão `NTSC` (sem desbotamento ou deslocamento DC na croma C em placa de captura) e comutação `PAL-M` (`VMODESEL = 0x8021`, `AIOF_FS0 = 0x40F0`/`0xC0F0`).
  2. Verificar se o endereço `IC3001` respondido no barramento é `0x90`/`0x92` (`BH7629KS2` Brasil/NA em `IIC5`) ou `0x94` (`C1AB2379` Europa em `IIC33`).
  3. Após estabilização térmica/elétrica do caminho SATA/`CH1`, testar `Stage15DigadiagTbc` com `M0KEEPALIVE` contínuo (`TBUS` `0xDC010010` com aritmética modular rollover-safe) e confirmar E-E TBC Passthrough estável em fita VHS real.

---

## Pendência #3 — Portão 4 Etapa 2 (`Nor-FROM` `SA11..SA14` Opt-In Sem Cartão SD)

- **Objetivo / Goal:** Validar boot 100% diskless/SD-less gravando o cabeçalho `NUAT` / módulo `Nor-FROM` em `SA11..SA14` (`0x80040000..`), hoje provado em `Mn103Vm` + dry-run SD `P4ZU` (`EV-20261123-025`).
- **Pré-Requisitos Obrigatórios (Não-Negociáveis):**
  1. Backup integral de `8 MiB` (`0x80000000..0x807FFFFF`) capturado da `S29JL064H` real e verificado por SHA-256 (`DUMPNOR` ou captura validada).
  2. Autorização explícita do operador com `--confirm-upper-nor` / `qPanadigaNorUnlock:CONFIRM_UPPER_NOR` e nonce efêmero único.
  3. IPL `SA0..SA10` (`256 KiB`) rigorosamente inalterado (read-back SHA-256 antes/depois idêntico bit a bit).

---

## Pendência #4 — Validação ao Vivo Pós-Auditoria Red-Team (Hardware + Software)

Confirmar em sessão controlada os caminhos endurecidos durante a remediação pós-auditoria Red-Team:

1. **PicoFW C11 (`picofw_hw.c` & `picofw_tbus.c`):**
   - Compilar UF2 RP2040/RP2350 atualizado e flashear Pico em modo BOOTSEL.
   - Validar `STATUS` / `picofw_hw_rail_snapshot` sob leitura concorrente com IRQ de `NSW5V` (cópia atômica sem race) e validar `M0KEEPALIVE` contínuo sem glitches de rollover em timer 64-bit.
2. **Express Mode & IPC/Nonces (`panadiga-desktop` / `panadiga-cli`):**
   - Testar no workbench UI o `Toast` no canto superior direito sem ocluir o botão técnico no rodapé direito da Missão SD.
   - Confirmar que a folha de segurança `pico-safety-sheet` e o portão Standby bloqueiam comandos destrutivos antes da confirmação, e que `pico_send_serial_command` + `pico_probe_davis_ide_command` validam corretamente o nonce efêmero de uso único na bancada real.
3. **DigaOS (`digaos_hw_adapt.c`):**
   - Verificar detecção dinâmica de geometria BGO (`8 MiB` `0x84130000` / `45` setores vs `4 MiB` `0x84200000` / `31` setores) e resolução de `IC3001` (`0x90/0x92` vs `0x94`) na sonda real.
4. **Controlador IR Kaseikyo & `SERV`:**
   - Após confirmar true Hardware Standby (`NSW5V=0` via `"BYE"`), validar `[CH UP]+[OPEN/CLOSE]+[REC]` (5 s -> Service Mode `SERV`) e macros Kaseikyo TX/RX via `panadiga-ir`.

---

## Pendência #5 — Fronteiras de Longo Prazo / Long-Term Research Frontiers

1. **Stubs `PANAMON1>` em SDRAM:** Regras `?\r` + espaçamento `300–350 µs/byte` drenando `SC0RXB`, sem jamais enviar frames GDB brutos `$m...#B1` para `PANAMON1>` (evitar comando `'B'`).
2. **`DAVIS CH0/CH1` & Cabo `P58001` / `StarTech IDE2SAT2`:** Medir `DRDY` (~`555 ms` com patch `1000 ms` `sata_bridge_fix`) após restauração física da SMPS e fita FFC `Type B` verificada antes de rodar formatação/gravação ao vivo em HDD `> 200 GB` (`LBA48` dinâmico).
3. Parser completo Upper `EEMUL` (`SA71..SA133`, tags `"1284"`), chave `PANAEUSB.FRM` (`DMR-EX97`), extensão NAND/eMMC (`XW300`/`BW`/`BWT`) e reprodução em 2ª unidade física (`N5_REPRODUCED`).

---

## Protocolo Obrigatório de Encerramento / Mandatory Closing Protocol

Ao finalizar cada sessão na bancada física:
1. Executar `ISOLATE` e confirmar retorno de todos os pinos de sinais em Alta Impedância (`Hi-Z`) e `VDD`/`NSW5V` estáveis via `STATUS` único.
2. Capturar logs completos UART com timestamp e registrar os novos hashes `SHA-256` em `docs/debug_logs/` e [`docs/evidence/ledger.json`](./evidence/ledger.json).
3. Desconectar primeiro a alimentação da unidade sob teste (se aplicável), depois o cabo USB do Pico.
