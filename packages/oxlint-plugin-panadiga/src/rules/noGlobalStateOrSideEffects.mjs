import {
  BROWSER_ADAPTER_ALLOWLIST,
  BROWSER_GLOBALS,
  MODULE_BOOT_ALLOWLIST,
  PURE_TOP_LEVEL_FACTORIES,
  STATEFUL_SINGLETON_ALLOWLIST,
} from '../constants.mjs';
import {
  getCalleeName,
  getFileInfo,
  getRootObjectName,
  getStaticPropertyName,
  isInsideFunctionScope,
  isLocalShadowed,
  isPropertyOrTypeIdentifier,
} from '../astUtils.mjs';

export const noGlobalStateOrSideEffects = {
  meta: {
    type: 'problem',
    docs: {
      description:
        'Forbid declare global, module-level side effects, global mutable state, and leaky DOM/window access.',
    },
    schema: [],
  },
  create(context) {
    const info = getFileInfo(context);
    if (!info.inSrc || info.isTest) return {};
    const allowBrowserRead = BROWSER_ADAPTER_ALLOWLIST.has(info.rel);
    const allowTopLevelBoot = MODULE_BOOT_ALLOWLIST.has(info.rel);

    return {
      TSModuleDeclaration(node) {
        context.report({
          node,
          message:
            'Ambient global/module declarations (`declare global` / `declare module`) are forbidden; use typed bridge accessors.',
        });
      },
      Program(program) {
        if (!allowTopLevelBoot) {
          const collectionNames = new Set(['Map', 'Set', 'WeakMap', 'WeakSet']);
          const inspectInitExpr = expr => {
            if (!expr) return;
            if (expr.type === 'ObjectExpression') {
              for (const prop of expr.properties ?? []) {
                if (prop.type === 'Property' || prop.type === 'ObjectProperty') {
                  inspectInitExpr(prop.value);
                } else if (prop.type === 'SpreadElement') {
                  inspectInitExpr(prop.argument);
                }
              }
              return;
            }
            if (expr.type === 'ArrayExpression') {
              for (const el of expr.elements ?? []) {
                inspectInitExpr(el);
              }
              return;
            }
            if (expr.type === 'NewExpression' && expr.callee?.type === 'Identifier') {
              if (collectionNames.has(expr.callee.name)) {
                context.report({
                  node: expr,
                  message: `Module-level mutable ${expr.callee.name} state is forbidden outside STATEFUL_SINGLETON_ALLOWLIST.`,
                });
              }
              return;
            }
            if (expr.type === 'CallExpression') {
              if (
                expr.callee?.type === 'FunctionExpression' ||
                expr.callee?.type === 'ArrowFunctionExpression'
              ) {
                const body = expr.callee.body;
                if (body?.type === 'BlockStatement') {
                  for (const innerStmt of body.body ?? []) {
                    if (innerStmt.type === 'ReturnStatement') {
                      inspectInitExpr(innerStmt.argument);
                    } else if (innerStmt.type === 'VariableDeclaration') {
                      for (const d of innerStmt.declarations ?? []) inspectInitExpr(d.init);
                    }
                  }
                } else {
                  inspectInitExpr(body);
                }
                return;
              }
              const calleeName = getCalleeName(expr.callee);
              if (
                typeof calleeName === 'string' &&
                /^(create|make|build|init)[A-Z]/.test(calleeName) &&
                !PURE_TOP_LEVEL_FACTORIES.has(calleeName)
              ) {
                context.report({
                  node: expr,
                  message: `Top-level stateful factory call '${calleeName}()' is forbidden outside allowlisted transport/store singletons.`,
                });
              }
              for (const arg of expr.arguments ?? []) inspectInitExpr(arg);
            }
          };

          for (const stmt of program.body ?? []) {
            if (stmt.type === 'ExpressionStatement' && !stmt.directive) {
              context.report({
                node: stmt,
                message: 'Top-level side-effect statement is forbidden at module scope.',
              });
              continue;
            }
            const decl =
              stmt.type === 'VariableDeclaration'
                ? stmt
                : stmt.type === 'ExportNamedDeclaration' && stmt.declaration?.type === 'VariableDeclaration'
                  ? stmt.declaration
                  : null;
            if (!decl || STATEFUL_SINGLETON_ALLOWLIST.has(info.rel)) continue;
            for (const item of decl.declarations ?? []) {
              inspectInitExpr(item.init);
            }
          }
        }
      },
      NewExpression(node) {
        const collectionNames = new Set(['Map', 'Set', 'WeakMap', 'WeakSet']);
        const statelessBuiltinCtors = new Set([
          'RegExp',
          'URL',
          'TextEncoder',
          'TextDecoder',
          'Uint8Array',
          'Int8Array',
          'Uint16Array',
          'Int16Array',
          'Uint32Array',
          'Int32Array',
          'Float32Array',
          'Float64Array',
          'BigInt64Array',
          'BigUint64Array',
        ]);
        if (
          isInsideFunctionScope(node) ||
          node.callee?.type !== 'Identifier' ||
          STATEFUL_SINGLETON_ALLOWLIST.has(info.rel)
        ) {
          return;
        }
        const ctorName = node.callee.name;
        if (collectionNames.has(ctorName)) {
          context.report({
            node,
            message: `Module-level mutable ${ctorName} state is forbidden outside STATEFUL_SINGLETON_ALLOWLIST.`,
          });
          return;
        }
        if (info.layer !== 'services' && !statelessBuiltinCtors.has(ctorName)) {
          context.report({
            node,
            message: `Top-level mutable singleton \`new ${ctorName}()\` is forbidden outside services/ and STATEFUL_SINGLETON_ALLOWLIST.`,
          });
        }
      },
      CallExpression(node) {
        const callee = node.callee;
        if (callee?.type === 'MemberExpression' && callee.object?.type === 'Identifier') {
          const prop = getStaticPropertyName(callee);
          if (
            callee.object.name === 'Object' &&
            (prop === 'defineProperty' || prop === 'defineProperties' || prop === 'setPrototypeOf')
          ) {
            context.report({
              node,
              message: `Mutating via Object.${prop}() in production is forbidden; construct immutable objects explicitly.`,
            });
            return;
          }
          if (
            callee.object.name === 'Reflect' &&
            (prop === 'set' ||
              prop === 'deleteProperty' ||
              prop === 'defineProperty' ||
              prop === 'setPrototypeOf')
          ) {
            context.report({
              node,
              message: `Mutating via Reflect.${prop}() in production is forbidden; derive a new immutable value instead.`,
            });
          }
        }
      },
      Identifier(node) {
        if (!BROWSER_GLOBALS.has(node.name)) return;
        if (isPropertyOrTypeIdentifier(node) || isLocalShadowed(context, node)) return;
        if (node.parent?.type === 'AssignmentExpression' && getRootObjectName(node.parent.left) === node.name) {
          context.report({
            node,
            message: `Assigning to global '${node.name}' is forbidden.`,
          });
          return;
        }
        if (!allowBrowserRead) {
          context.report({
            node,
            message: `Direct browser global '${node.name}' access is forbidden outside services/store storage/platform/pointer hook adapters.`,
          });
        }
      },
    };
  },
};
