import { useState, useEffect, useCallback } from 'react';
import { useAbortSlot } from '@/hooks/useAbortSlot';
import type { SystemOverview } from '@/models';
import { fetchSystemOverview } from '@/services/systemService';
import { logger } from '@/utils/logger';

export function useDashboardViewModel() {
  const [overview, setOverview] = useState<SystemOverview | null>(null);
  const [loading, setLoading] = useState<boolean>(true);
  const [error, setError] = useState<string | null>(null);
  const { acquire, release } = useAbortSlot();

  const fetchOverview = useCallback(async () => {
    const controller = acquire();
    setLoading(true);
    setError(null);
    try {
      const data = await fetchSystemOverview();
      if (!controller.signal.aborted) {
        setOverview(data);
      }
    } catch (err) {
      if (!controller.signal.aborted) {
        const msg = err instanceof Error ? err.message : String(err);
        setError(msg);
        logger.error('DashboardViewModel', 'Error fetching system overview', err);
      }
    } finally {
      release(controller);
      if (!controller.signal.aborted) {
        setLoading(false);
      }
    }
  }, [acquire, release]);

  useEffect(() => {
    const controller = new AbortController();
    void Promise.resolve().then(() => {
      if (!controller.signal.aborted) {
        void fetchOverview();
      }
    });
    return () => controller.abort();
  }, [fetchOverview]);

  return {
    overview,
    loading,
    error,
    refresh: fetchOverview,
  };
}
