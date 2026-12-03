import { LAYER_ALLOW_MAP } from '../constants.mjs';
import { getFileInfo, resolveInternalLayer } from '../astUtils.mjs';

export const mvvmStrictBoundaries = {
  meta: {
    type: 'problem',
    docs: {
      description: 'Enforce strict directed MVVM & Clean Architecture import boundaries.',
    },
    schema: [],
  },
  create(context) {
    const info = getFileInfo(context);
    if (!info.inSrc || info.isTest) return {};
    const allowedLayers = LAYER_ALLOW_MAP[info.layer] ?? LAYER_ALLOW_MAP.root;

    const validateSpecifier = (reportNode, specifier) => {
      if (!specifier) return;
      if (specifier.startsWith('@tauri-apps/')) {
        if (info.layer !== 'services') {
          context.report({
            node: reportNode,
            message: `MVVM violation: '@tauri-apps/*' imports are allowed ONLY in src/services/ (found in '${info.layer}').`,
          });
        }
        return;
      }
      if (
        specifier === 'react' ||
        specifier.startsWith('react/') ||
        specifier === 'react-dom' ||
        specifier.startsWith('react-dom/')
      ) {
        if (
          info.layer === 'models' ||
          info.layer === 'types' ||
          info.layer === 'constants' ||
          info.layer === 'utils' ||
          info.layer === 'lib' ||
          info.layer === 'config' ||
          info.layer === 'services' ||
          (info.layer === 'store' && info.rel !== 'store/hooks.ts')
        ) {
          context.report({
            node: reportNode,
            message: `MVVM violation: '${info.layer}' must stay UI-framework-free (cannot import '${specifier}').`,
          });
        }
        return;
      }
      if (specifier === 'react-redux' || specifier.startsWith('@reduxjs/')) {
        if (info.layer !== 'store' && info.layer !== 'root') {
          context.report({
            node: reportNode,
            message: `MVVM violation: direct Redux package '${specifier}' is encapsulated in src/store/ (use @/store/hooks instead).`,
          });
        }
        return;
      }

      const resolved = resolveInternalLayer(info.rel, specifier);
      if (resolved.externalRepoAsset) {
        if (info.layer !== 'constants' || !specifier.endsWith('.json')) {
          context.report({
            node: reportNode,
            message: `Import escaping src/ ('${specifier}') is restricted to JSON SSOT catalogs in src/constants/.`,
          });
        }
        return;
      }
      if (!resolved.internal || !resolved.targetLayer) return;

      if (resolved.targetPath === 'services/ipc' && info.layer !== 'services') {
        context.report({
          node: reportNode,
          message:
            "MVVM violation: direct '@/services/ipc' access is restricted to src/services/; import a domain service wrapper instead.",
        });
        return;
      }

      if (!allowedLayers.has(resolved.targetLayer)) {
        context.report({
          node: reportNode,
          message: `MVVM boundary violation: layer '${info.layer}' cannot import from layer '${resolved.targetLayer}' ('${specifier}').`,
        });
      }
    };

    return {
      ImportDeclaration(node) {
        validateSpecifier(node, node.source?.value);
      },
      ExportNamedDeclaration(node) {
        if (node.source) validateSpecifier(node, node.source.value);
      },
      ExportAllDeclaration(node) {
        validateSpecifier(node, node.source?.value);
      },
      ImportExpression(node) {
        const src = node.source;
        if (src?.type === 'Literal' && typeof src.value === 'string') {
          validateSpecifier(node, src.value);
        } else if (
          src?.type === 'TemplateLiteral' &&
          (src.expressions?.length ?? 0) === 0 &&
          src.quasis?.length === 1
        ) {
          validateSpecifier(node, src.quasis[0]?.value?.cooked ?? src.quasis[0]?.value?.raw ?? '');
        } else {
          context.report({
            node,
            message: 'Dynamic non-literal import() bypasses static MVVM layer boundary analysis.',
          });
        }
      },
    };
  },
};
