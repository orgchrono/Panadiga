/**
 * @file store/slices/shellSlice.ts
 * @brief Redux slice for top-level navigation view, mobile drawer, live telemetry summary, and Rust Hardware SSOT.
 */

import { createAsyncThunk, createSlice, type PayloadAction } from '@reduxjs/toolkit';
import { translate } from '@/i18n/useTranslation';
import type { HardwareSsotSpec, PicoDeviceStatus, ViewKey } from '@/models';
import { fetchHardwareSsotSpec } from '@/services/systemService';
import type { ShellTelemetryStatus } from '@/types/workbench';

export interface ShellSliceState {
  readonly currentView: ViewKey;
  readonly mobileNavOpen: boolean;
  readonly hardwareStatus: ShellTelemetryStatus;
  readonly ssot: HardwareSsotSpec | null;
  readonly ssotLoaded: boolean;
  readonly ssotLoading: boolean;
  readonly ssotError: string | null;
}

const initialState: ShellSliceState = {
  currentView: 'dashboard',
  mobileNavOpen: false,
  hardwareStatus: { connected: false, vdd_volts: 0.0 },
  ssot: null,
  ssotLoaded: false,
  ssotLoading: false,
  ssotError: null,
};

function mergeTelemetryStatus(
  prev: ShellTelemetryStatus,
  incoming: PicoDeviceStatus,
): ShellTelemetryStatus {
  const connected = Boolean(incoming.connected);
  const rawVdd = Number(incoming.vdd_volts ?? 0);
  const standbyOrFault =
    !connected ||
    incoming.nsw5v_high === false ||
    incoming.fault_latch === true ||
    incoming.target_powered === false;
  const vddVolts = standbyOrFault
    ? rawVdd
    : Number.isFinite(rawVdd) && rawVdd > 0
      ? rawVdd
      : prev.connected && prev.vdd_volts > 0
        ? prev.vdd_volts
        : rawVdd;
  return { connected, vdd_volts: vddVolts };
}

export const fetchHardwareSsot = createAsyncThunk<
  HardwareSsotSpec,
  boolean | undefined,
  { state: { shell: ShellSliceState } }
>(
  'shell/fetchHardwareSsot',
  async (_forceReload, { rejectWithValue }) => {
    try {
      const spec = await fetchHardwareSsotSpec();
      if (!spec || !Array.isArray(spec.pico_commands) || spec.pico_commands.length === 0) {
        return rejectWithValue(translate('errors.ssot.emptyOrInvalid'));
      }
      return spec;
    } catch (err) {
      return rejectWithValue(err instanceof Error ? err.message : String(err));
    }
  },
  {
    condition: (forceReload, { getState }) => {
      if (forceReload) return true;
      const { ssotLoaded, ssotLoading } = getState().shell;
      return !ssotLoaded && !ssotLoading;
    },
  },
);

const shellSlice = createSlice({
  name: 'shell',
  initialState,
  reducers: {
    setCurrentView(state, action: PayloadAction<ViewKey>) {
      return { ...state, currentView: action.payload };
    },
    setMobileNavOpen(state, action: PayloadAction<boolean>) {
      return { ...state, mobileNavOpen: action.payload };
    },
    applyTelemetryStatus(state, action: PayloadAction<PicoDeviceStatus>) {
      const nextHw = mergeTelemetryStatus(state.hardwareStatus, action.payload);
      if (
        nextHw.connected === state.hardwareStatus.connected &&
        nextHw.vdd_volts === state.hardwareStatus.vdd_volts
      ) {
        return state;
      }
      return {
        ...state,
        hardwareStatus: nextHw,
      };
    },
    resetSsotState(state) {
      return {
        ...state,
        ssot: null,
        ssotLoaded: false,
        ssotLoading: false,
        ssotError: null,
      };
    },
  },
  extraReducers: builder => {
    builder
      .addCase(fetchHardwareSsot.pending, state => ({
        ...state,
        ssotLoading: true,
        ssotError: null,
      }))
      .addCase(fetchHardwareSsot.fulfilled, (state, action) => ({
        ...state,
        ssot: action.payload,
        ssotLoaded: true,
        ssotLoading: false,
        ssotError: null,
      }))
      .addCase(fetchHardwareSsot.rejected, (state, action) => ({
        ...state,
        ssot: null,
        ssotLoaded: false,
        ssotLoading: false,
        ssotError:
          typeof action.payload === 'string'
            ? action.payload
            : action.error.message ?? translate('errors.ssot.loadFailed'),
      }));
  },
});

export const { setCurrentView, setMobileNavOpen, applyTelemetryStatus, resetSsotState } =
  shellSlice.actions;

export const shellReducer = shellSlice.reducer;
