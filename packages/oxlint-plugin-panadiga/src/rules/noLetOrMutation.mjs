import {
  COLLECTION_MUTATION_ALLOWLIST,
  COLLECTION_MUTATION_METHODS,
  MUTATING_ARRAY_METHODS,
  OOP_CLASS_ALLOWLIST,
  TIMER_REF_ALLOWLIST,
} from '../constants.mjs';
import {
  getCalleeName,
  getFileInfo,
  getStaticPropertyName,
  isAllowedFactoryLetAssignment,
  isAllowedFactoryLetDeclaration,
} from '../astUtils.mjs';

export const noLetOrMutation = {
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
          const hasForbiddenTypeParam = typeNode => {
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
