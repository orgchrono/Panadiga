import {
  BROWSER_ADAPTER_ALLOWLIST,
  BROWSER_GLOBALS,
  COLLECTION_MUTATION_ALLOWLIST,
  COLLECTION_MUTATION_METHODS,
  HARDWARE_HEX_RAWS,
  HARDWARE_HEX_STRING_TOKENS,
  HARDWARE_MAGIC_NUMBERS,
  HARDWARE_WIRE_STRINGS,
  IPC_FUNCTIONS,
  JSX_PROSE_ATTRS,
  LAYER_ALLOW_MAP,
  MODULE_BOOT_ALLOWLIST,
  MUTATING_ARRAY_METHODS,
  OOP_CLASS_ALLOWLIST,
  PURE_TOP_LEVEL_FACTORIES,
  STATEFUL_SINGLETON_ALLOWLIST,
  TIMER_REF_ALLOWLIST,
  USER_FACING_CALLS,
} from './constants.mjs';
import {
  findDirectLiteralInErrorExpr,
  findHardwareHexToken,
  getCalleeName,
  getFileInfo,
  getRootObjectName,
  getStaticPropertyName,
  hasAriaSingleWordProse,
  hasAsConstAnnotation,
  inspectProseInArg,
  isAllowedFactoryLetAssignment,
  isAllowedFactoryLetDeclaration,
  isInsideFunctionScope,
  isLocalShadowed,
  isPropertyOrTypeIdentifier,
  isUserFacingSetterName,
  looksLikeProseLiteral,
  resolveInternalLayer,
} from './astUtils.mjs';

const noUnsafeTypeCast = {
  meta: {
    type: 'problem',
    docs: {
      description: 'Disallow any, as unknown, double type assertions, and unsafe narrowing casts.',
    },
    schema: [],
  },
  create(context) {
    const info = getFileInfo(context);
    if (!info.inSrc) return {};
    return {
      TSAnyKeyword(node) {
        context.report({
          node,
          message:
            "Explicit 'any' type is forbidden; model domain contracts explicitly or validate 'unknown' with type guards.",
        });
      },
      TSTypeAssertion(node) {
        context.report({
          node,
          message:
            "Legacy angle-bracket type assertion '<T>expr' is forbidden; use runtime type guards or 'satisfies'.",
        });
      },
      TSAsExpression(node) {
        if (hasAsConstAnnotation(node)) {
          return;
        }
        const annType = node.typeAnnotation?.type;
        if (annType === 'TSAnyKeyword') {
          context.report({
            node,
            message: "Unsafe cast 'as any' is forbidden.",
          });
          return;
        }
        if (annType === 'TSUnknownKeyword' || node.expression?.type === 'TSAsExpression') {
          context.report({
            node,
            message:
              "Chained or widening cast ('as unknown' / 'as unknown as T') is forbidden; narrow with runtime type guards.",
          });
          return;
        }
        if (!info.isTest) {
          context.report({
            node,
            message:
              "Type assertion 'as Type' is forbidden in production; use 'satisfies', 'oneOfGuard', 'safeParseJson', or a type predicate.",
          });
        }
      },
    };
  },
};

const noLetOrMutation = {
  meta: {
    type: 'problem',
    docs: {
      description:
        'Enforce immutable FP style: allow let only inside closed non-UI create* factory closures; ban loops, mutations, ++/--, delete, and OOP classes.',
    },
    schema: [],
  },
  create(context) {
    const info = getFileInfo(context);
    if (!info.inSrc || info.isTest) return {};
    const allowCollectionMutations =
      COLLECTION_MUTATION_ALLOWLIST.has(info.rel) || TIMER_REF_ALLOWLIST.has(info.rel);

    const reportLoop = node =>
      context.report({
        node,
        message: `Imperative '${node.type}' loop is forbidden; prefer .map, .filter, .reduce, .some, .every, or recursion.`,
      });

    return {
      VariableDeclaration(node) {
        if (node.kind === 'var') {
          context.report({
            node,
            message: "Mutable 'var' declaration is forbidden; use immutable 'const' expressions.",
          });
          return;
        }
        if (node.kind === 'let' && !isAllowedFactoryLetDeclaration(node, info)) {
          context.report({
            node,
            message:
              "Mutable 'let' is forbidden outside closed non-UI create* closure factories; prefer immutable 'const' expressions.",
          });
        }
      },
      ForStatement: reportLoop,
      ForInStatement: reportLoop,
      ForOfStatement: reportLoop,
      WhileStatement: reportLoop,
      DoWhileStatement: reportLoop,
      UpdateExpression(node) {
        context.report({
          node,
          message: `In-place update operator '${node.operator}' is forbidden.`,
        });
      },
      AssignmentExpression(node) {
        if (isAllowedFactoryLetAssignment(node, info)) {
          return;
        }
        context.report({
          node,
          message: `Reassignment/mutation via '${node.operator}' is forbidden; derive a new immutable value instead.`,
        });
      },
      UnaryExpression(node) {
        if (node.operator === 'delete') {
          context.report({
            node,
            message: "Mutating 'delete' operator is forbidden; construct a new object without the key.",
          });
        }
      },
      ClassDeclaration(node) {
        if (OOP_CLASS_ALLOWLIST.has(info.rel)) {
          return;
        }
        context.report({
          node,
          message: 'OOP class declarations are forbidden; use pure functions, hooks, and immutable closures.',
        });
      },
      ClassExpression(node) {
        context.report({
          node,
          message: 'OOP class expressions are forbidden; use pure functions and closures.',
        });
      },
      ThisExpression(node) {
        if (OOP_CLASS_ALLOWLIST.has(info.rel)) {
          return;
        }
        context.report({
          node,
          message: "Use of 'this' is forbidden outside allowlisted React ErrorBoundary; use closures and pure functions.",
        });
      },
      CallExpression(node) {
        if (getCalleeName(node.callee) === 'useRef') {
          const forbiddenCollections = new Set(['Map', 'Set', 'WeakMap', 'WeakSet']);
          const initArg = node.arguments?.[0];
          if (
            initArg?.type === 'NewExpression' &&
            initArg.callee?.type === 'Identifier' &&
            forbiddenCollections.has(initArg.callee.name)
          ) {
            context.report({
              node: initArg,
              message:
                'Storing mutable collections (Map/Set/WeakMap/WeakSet) inside useRef() is forbidden; use a closed create* disposable registry via useState(() => createDisposable*()).',
            });
            return;
          }
          const hasForbiddenTypeParam = (typeNode) => {
            if (!typeNode) return false;
            if (
              typeNode.type === 'TSTypeReference' &&
              typeNode.typeName?.type === 'Identifier' &&
              forbiddenCollections.has(typeNode.typeName.name)
            ) {
              return true;
            }
            if (typeNode.type === 'TSUnionType' && Array.isArray(typeNode.types)) {
              return typeNode.types.some(hasForbiddenTypeParam);
            }
            return false;
          };
          const typeParams = node.typeArguments?.params ?? node.typeParameters?.params ?? [];
          if (typeParams.some(hasForbiddenTypeParam)) {
            context.report({
              node,
              message:
                'Typing useRef<Map|Set|WeakMap|WeakSet>() is forbidden; use a closed create* disposable registry via useState(() => createDisposable*()).',
            });
            return;
          }
        }
        const callee = node.callee;
        if (!callee || callee.type !== 'MemberExpression') {
          return;
        }
        const propName = getStaticPropertyName(callee);
        if (!propName) return;

        if (
          (propName === 'call' || propName === 'apply' || propName === 'bind') &&
          callee.object?.type === 'MemberExpression'
        ) {
          const innerProp = getStaticPropertyName(callee.object);
          if (innerProp && MUTATING_ARRAY_METHODS.has(innerProp)) {
            context.report({
              node,
              message: `Mutating via '.${innerProp}.${propName}()' is forbidden; use immutable spread/slice/map/filter helpers.`,
            });
            return;
          }
          if (innerProp && !allowCollectionMutations && COLLECTION_MUTATION_METHODS.has(innerProp)) {
            context.report({
              node,
              message: `In-place collection mutation '.${innerProp}.${propName}()' is forbidden outside transport services.`,
            });
            return;
          }
        }

        if (MUTATING_ARRAY_METHODS.has(propName)) {
          context.report({
            node,
            message: `Mutating array method '.${propName}()' is forbidden; use immutable spread/slice/map/filter helpers.`,
          });
          return;
        }

        if (
          callee.object?.type === 'Identifier' &&
          callee.object.name === 'Object' &&
          propName === 'assign' &&
          node.arguments[0]?.type !== 'ObjectExpression'
        ) {
          context.report({
            node,
            message: "Mutating Object.assign(target, ...) is forbidden; use object spread '{ ...a, ...b }'.",
          });
          return;
        }

        if (!allowCollectionMutations && COLLECTION_MUTATION_METHODS.has(propName)) {
          context.report({
            node,
            message: `In-place collection mutation '.${propName}()' is forbidden outside transport services.`,
          });
        }
      },
    };
  },
};

const noGlobalStateOrSideEffects = {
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
        if (
          info.layer !== 'services' &&
          !statelessBuiltinCtors.has(ctorName)
        ) {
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

const mvvmStrictBoundaries = {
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

const PROSE_CHECKED_LAYERS = new Set([
  'services',
  'viewmodels',
  'store',
  'context',
  'hooks',
  'utils',
]);

const zeroHardcode = {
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
        if (looksLikeProseLiteral(trimmed) && trimmed !== 'DIGA SUITE') {
          context.report({
            node,
            message: `Hardcoded JSX text '${trimmed.slice(0, 48)}' is forbidden; move user-facing text to src/locales/<lang>/<domain>.json via t().`,
          });
        }
      },
      JSXExpressionContainer(node) {
        if (info.layer !== 'views' && info.layer !== 'components' && info.layer !== 'root') return;
        if (node.parent?.type !== 'JSXElement' && node.parent?.type !== 'JSXFragment') return;
        const hit = inspectProseInArg(node.expression);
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

const noLintSuppression = {
  meta: {
    type: 'problem',
    docs: {
      description: 'Ban inline linter/TypeScript suppression comments and custom ambient .d.ts declarations.',
    },
    schema: [],
  },
  create(context) {
    const info = getFileInfo(context);
    if (!info.inSrc) return {};
    return {
      Program(node) {
        if (info.rel.endsWith('.d.ts') && info.rel !== 'vite-env.d.ts') {
          context.report({
            node,
            message: `Ambient declaration file '${info.rel}' breaks modern ES module typing; remove .d.ts and use explicit module exports + type guards.`,
          });
        }
        const comments = context.sourceCode?.getAllComments?.() ?? [];
        for (const comment of comments) {
          if (
            /(?:\b(?:eslint-disable|oxlint-disable)\b|@ts-(?:ignore|expect-error|nocheck)\b)/i.test(
              comment.value,
            )
          ) {
            context.report({
              node: comment,
              message:
                'Inline lint/TypeScript suppression directives are forbidden; resolve the root architectural or type issue cleanly.',
            });
          }
        }
      },
    };
  },
};

const ALLOWED_BUTTON_TYPES = new Set(['button', 'submit', 'reset']);

function getButtonTypeValue(attr) {
  if (!attr?.value) return null;
  if (attr.value.type === 'Literal' && typeof attr.value.value === 'string') {
    return attr.value.value;
  }
  if (
    attr.value.type === 'JSXExpressionContainer' &&
    attr.value.expression?.type === 'Literal' &&
    typeof attr.value.expression.value === 'string'
  ) {
    return attr.value.expression.value;
  }
  return null;
}

const uxWorkbenchIntegrity = {
  meta: {
    type: 'problem',
    docs: {
      description:
        'Enforce explicit <button type="..."> and forbid inline non-CSS-variable style objects in UI layers.',
    },
    schema: [],
  },
  create(context) {
    const info = getFileInfo(context);
    if (
      !info.inSrc ||
      info.isTest ||
      (info.layer !== 'views' && info.layer !== 'components' && info.layer !== 'root')
    ) {
      return {};
    }
    return {
      JSXOpeningElement(node) {
        const attrs = node.attributes ?? [];
        if (node.name?.type === 'JSXIdentifier' && node.name.name === 'button') {
          const typeAttr = attrs.find(
            attr =>
              attr.type === 'JSXAttribute' &&
              attr.name?.type === 'JSXIdentifier' &&
              attr.name.name === 'type',
          );
          const typeVal = getButtonTypeValue(typeAttr);
          if (!typeVal || !ALLOWED_BUTTON_TYPES.has(typeVal)) {
            context.report({
              node: typeAttr ?? node,
              message:
                '<button> must declare an explicit literal type attribute ("button", "submit", or "reset").',
            });
          }
        }

        const styleAttr = attrs.find(
          attr =>
            attr.type === 'JSXAttribute' &&
            attr.name?.type === 'JSXIdentifier' &&
            attr.name.name === 'style',
        );
        if (
          styleAttr?.value?.type === 'JSXExpressionContainer' &&
          styleAttr.value.expression?.type === 'ObjectExpression'
        ) {
          for (const prop of styleAttr.value.expression.properties ?? []) {
            if (prop.type === 'SpreadElement') {
              context.report({
                node: prop,
                message:
                  'Spread inside inline style={{ ... }} is forbidden; only explicit CSS custom properties (--*) are allowed.',
              });
              continue;
            }
            const isCssVarKey =
              (prop.type === 'Property' || prop.type === 'ObjectProperty') &&
              !prop.computed &&
              prop.key?.type === 'Literal' &&
              typeof prop.key.value === 'string' &&
              prop.key.value.startsWith('--');
            if (!isCssVarKey) {
              context.report({
                node: prop,
                message:
                  'Inline style={{ ... }} objects may only set CSS custom properties (--*); use Tailwind CSS utility classes instead.',
              });
            }
          }
        }
      },
    };
  },
};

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
