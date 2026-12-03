import {
  HARDWARE_HEX_RAWS,
  HARDWARE_HEX_STRING_TOKENS,
  HARDWARE_MAGIC_NUMBERS,
  HARDWARE_WIRE_STRINGS,
  IPC_FUNCTIONS,
  JSX_PROSE_ATTRS,
  USER_FACING_CALLS,
} from '../constants.mjs';
import {
  findDirectLiteralInErrorExpr,
  findHardwareHexToken,
  getCalleeName,
  getFileInfo,
  hasAriaSingleWordProse,
  inspectProseInArg,
  isForbiddenSingleWordUiLabel,
  isLocalShadowed,
  isUserFacingSetterName,
  looksLikeProseLiteral,
} from '../astUtils.mjs';

const PROSE_CHECKED_LAYERS = new Set([
  'services',
  'viewmodels',
  'store',
  'context',
  'hooks',
  'utils',
]);

export const zeroHardcode = {
  meta: {
    type: 'problem',
    docs: {
      description:
        'Ban hardcoded error strings in throw, toast/log prose in logic, hardware magic values, raw IPC, console.*, and t() fallbacks.',
    },
    schema: [],
  },
  create(context) {
    const info = getFileInfo(context);
    if (!info.inSrc || info.isTest) return {};
    const allowHardwareLiterals = info.layer === 'constants' || info.layer === 'models';
    const allowInternalSchemaThrows = info.rel.startsWith('constants/hardwareSpecs/');

    return {
      ThrowStatement(node) {
        if (allowInternalSchemaThrows) return;
        const literalHit = findDirectLiteralInErrorExpr(node.argument);
        if (literalHit) {
          context.report({
            node: literalHit,
            message:
              "Hardcoded string in 'throw' is forbidden; use translate('errors....') from '@/i18n/useTranslation'.",
          });
        }
      },
      CallExpression(node) {
        const calleeName = getCalleeName(node.callee);

        if (
          node.callee?.type === 'MemberExpression' &&
          !node.callee.computed &&
          node.callee.object?.type === 'Identifier' &&
          node.callee.object.name === 'console' &&
          !isLocalShadowed(context, node.callee.object)
        ) {
          context.report({
            node,
            message: "Direct 'console.*' call is forbidden; use structured telemetry via '@/utils/logger'.",
          });
          return;
        }

        if (calleeName && IPC_FUNCTIONS.has(calleeName) && info.layer !== 'services') {
          context.report({
            node,
            message: `Direct IPC transport call '${calleeName}()' is forbidden outside src/services/.`,
          });
          return;
        }

        if (
          (calleeName === 't' || calleeName === 'translate') &&
          node.arguments.length >= 2 &&
          node.arguments[1]?.type === 'Literal' &&
          typeof node.arguments[1].value === 'string'
        ) {
          context.report({
            node: node.arguments[1],
            message:
              'Inline fallback string in translation call is forbidden; define the key under src/locales/<lang>/<domain>.json.',
          });
          return;
        }

        if (
          calleeName === 'Error' &&
          node.parent?.type !== 'ThrowStatement' &&
          !allowInternalSchemaThrows
        ) {
          const hit = findDirectLiteralInErrorExpr(node);
          if (hit) {
            context.report({
              node: hit,
              message: "Hardcoded Error(...) literal is forbidden; use translate('errors....').",
            });
          }
        }

        if (
          calleeName &&
          (USER_FACING_CALLS.has(calleeName) || isUserFacingSetterName(calleeName)) &&
          (info.layer === 'services' ||
            info.layer === 'viewmodels' ||
            info.layer === 'store' ||
            info.layer === 'context' ||
            info.layer === 'views' ||
            info.layer === 'components' ||
            info.layer === 'root')
        ) {
          for (const arg of node.arguments ?? []) {
            const hit = inspectProseInArg(arg);
            if (hit) {
              context.report({
                node: hit,
                message: `Hardcoded user-facing text in '${calleeName}()' is forbidden; use i18n translate()/t().`,
              });
            }
          }
        }
      },
      NewExpression(node) {
        if (allowInternalSchemaThrows) return;
        if (node.callee?.type === 'Identifier' && node.callee.name === 'Error') {
          const hit = findDirectLiteralInErrorExpr(node);
          if (hit) {
            context.report({
              node: hit,
              message:
                "Hardcoded string in 'new Error()' is forbidden; use translate('errors....') from '@/i18n/useTranslation'.",
            });
          }
        }
      },
      ReturnStatement(node) {
        if (!PROSE_CHECKED_LAYERS.has(info.layer)) {
          return;
        }
        if (node.argument?.type === 'ObjectExpression') {
          const hit = inspectProseInArg(node.argument);
          if (hit) {
            context.report({
              node: hit,
              message:
                'Hardcoded user-facing message/error string in service or viewmodel return value is forbidden; use translate().',
            });
          }
        }
      },
      ArrowFunctionExpression(node) {
        if (!PROSE_CHECKED_LAYERS.has(info.layer)) {
          return;
        }
        if (node.body?.type === 'ObjectExpression') {
          const hit = inspectProseInArg(node.body);
          if (hit) {
            context.report({
              node: hit,
              message:
                'Hardcoded user-facing message/error string in arrow return object is forbidden; use translate().',
            });
          }
        }
      },
      VariableDeclarator(node) {
        if (!PROSE_CHECKED_LAYERS.has(info.layer)) {
          return;
        }
        if (node.init?.type === 'ArrayExpression' || node.init?.type === 'ObjectExpression') {
          const hit = inspectProseInArg(node.init);
          if (hit) {
            context.report({
              node: hit,
              message:
                'Hardcoded user-facing message/error string in service or viewmodel table is forbidden; use translate().',
            });
          }
        }
      },
      Literal(node) {
        if (allowHardwareLiterals || info.layer === 'locales') return;
        const rawLower = typeof node.raw === 'string' ? node.raw.toLowerCase() : '';
        if (
          typeof node.value === 'number' &&
          (HARDWARE_MAGIC_NUMBERS.has(node.value) || HARDWARE_HEX_RAWS.has(rawLower))
        ) {
          context.report({
            node,
            message: `Hardcoded hardware constant (${node.raw ?? node.value}) is forbidden outside src/constants/; import the canonical SSOT constant.`,
          });
          return;
        }
        if (typeof node.value === 'string') {
          if (HARDWARE_WIRE_STRINGS.has(node.value)) {
            context.report({
              node,
              message: `Hardcoded protocol/address constant '${node.value}' is forbidden outside src/constants/.`,
            });
            return;
          }
          const hexToken = findHardwareHexToken(node.value, HARDWARE_HEX_STRING_TOKENS);
          if (hexToken) {
            context.report({
              node,
              message: `Hardcoded hardware address token '${hexToken}' is forbidden outside src/constants/; import from SSOT.`,
            });
          }
        }
      },
      TemplateLiteral(node) {
        if (allowHardwareLiterals || info.layer === 'locales') return;
        const rawText = (node.quasis ?? []).map(q => q.value?.raw ?? '').join(' ');
        const hexToken = findHardwareHexToken(rawText, HARDWARE_HEX_STRING_TOKENS);
        if (hexToken) {
          context.report({
            node,
            message: `Hardcoded hardware address token '${hexToken}' is forbidden in template strings outside src/constants/.`,
          });
        }
      },
      JSXText(node) {
        if (info.layer !== 'views' && info.layer !== 'components' && info.layer !== 'root') return;
        const trimmed = String(node.value ?? '').replace(/\s+/g, ' ').trim();
        if (
          (looksLikeProseLiteral(trimmed) || isForbiddenSingleWordUiLabel(trimmed)) &&
          trimmed !== 'DIGA SUITE'
        ) {
          context.report({
            node,
            message: `Hardcoded JSX text '${trimmed.slice(0, 48)}' is forbidden; move user-facing text to src/locales/<lang>/<domain>.json via t().`,
          });
        }
      },
      JSXExpressionContainer(node) {
        if (info.layer !== 'views' && info.layer !== 'components' && info.layer !== 'root') return;
        if (node.parent?.type !== 'JSXElement' && node.parent?.type !== 'JSXFragment') return;
        const hit = inspectProseInArg(node.expression, true);
        if (hit && !(hit.type === 'Literal' && hit.value === 'DIGA SUITE')) {
          context.report({
            node: hit,
            message:
              'Hardcoded JSX prose expression is forbidden; move user-facing text to src/locales/<lang>/<domain>.json via t().',
          });
        }
      },
      JSXAttribute(node) {
        if (info.layer !== 'views' && info.layer !== 'components' && info.layer !== 'root') return;
        const attrName = node.name?.type === 'JSXIdentifier' ? node.name.name : null;
        if (!attrName || !JSX_PROSE_ATTRS.has(attrName)) return;
        if (node.value?.type === 'Literal' && typeof node.value.value === 'string') {
          const isAriaLabel = attrName === 'aria-label' || attrName === 'ariaLabel';
          if (
            looksLikeProseLiteral(node.value.value) ||
            (isAriaLabel && hasAriaSingleWordProse(node.value.value))
          ) {
            context.report({
              node: node.value,
              message: `Hardcoded JSX prop '${attrName}="${node.value.value.slice(0, 40)}"' is forbidden; use t('...').`,
            });
          }
        } else if (node.value?.type === 'JSXExpressionContainer') {
          const hit = inspectProseInArg(node.value.expression);
          if (hit) {
            context.report({
              node: hit,
              message: `Hardcoded JSX prop expression for '${attrName}' is forbidden; use t('...').`,
            });
            return;
          }
          if (
            (attrName === 'aria-label' || attrName === 'ariaLabel') &&
            node.value.expression?.type === 'TemplateLiteral'
          ) {
            const rawJoined = (node.value.expression.quasis ?? [])
              .map(q => q.value?.raw ?? '')
              .join(' ');
            if (hasAriaSingleWordProse(rawJoined)) {
              context.report({
                node: node.value.expression,
                message: `Hardcoded JSX prop template prose for '${attrName}' is forbidden; use t('...').`,
              });
            }
          }
        }
      },
    };
  },
};
