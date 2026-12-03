import { noUnsafeTypeCast } from './rules/noUnsafeTypeCast.mjs';
import { noLetOrMutation } from './rules/noLetOrMutation.mjs';
import { noGlobalStateOrSideEffects } from './rules/noGlobalStateOrSideEffects.mjs';
import { mvvmStrictBoundaries } from './rules/mvvmStrictBoundaries.mjs';
import { zeroHardcode } from './rules/zeroHardcode.mjs';
import { noLintSuppression } from './rules/noLintSuppression.mjs';
import { uxWorkbenchIntegrity } from './rules/uxWorkbenchIntegrity.mjs';

export default {
  meta: { name: 'panadiga' },
  rules: {
    'no-unsafe-type-cast': noUnsafeTypeCast,
    'no-let-or-mutation': noLetOrMutation,
    'no-global-state-or-side-effects': noGlobalStateOrSideEffects,
    'mvvm-strict-boundaries': mvvmStrictBoundaries,
    'zero-hardcode': zeroHardcode,
    'no-lint-suppression': noLintSuppression,
    'ux-workbench-integrity': uxWorkbenchIntegrity,
  },
};
