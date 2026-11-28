/**
 * @file viewmodels/useExpressSelfTestViewModel.ts
 * @brief ViewModel driving the 1-Click Express Health Check & Simulator Test panel.
 */

import { useCallback, useState } from 'react';
import {
  formatExpressError,
  runExpressSelfTest,
  type ExpressSelfTestReport,
} from './expressMissionLogic';

export function useExpressSelfTestViewModel() {
  const [running, setRunning] = useState(false);
  const [report, setReport] = useState<ExpressSelfTestReport | null>(null);
  const [error, setError] = useState<string | null>(null);

  const executeSelfTest = useCallback(async () => {
    setError(null);
    setRunning(true);
    try {
      const next = await runExpressSelfTest();
      setReport(next);
    } catch (err) {
      setError(formatExpressError(err));
    } finally {
      setRunning(false);
    }
  }, []);

  return {
    running,
    report,
    error,
    executeSelfTest,
  };
}
