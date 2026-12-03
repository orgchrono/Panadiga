import { getFileInfo, hasAsConstAnnotation } from '../astUtils.mjs';

export const noUnsafeTypeCast = {
  meta: {
    type: 'problem',
    docs: {
      description:
        'Disallow any, as unknown, double type assertions, non-null assertions (!), and unsafe narrowing casts.',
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
      TSNonNullExpression(node) {
        if (!info.isTest) {
          context.report({
            node,
            message:
              "Non-null assertion operator '!' is forbidden in production; narrow explicitly with a guard or fallback.",
          });
        }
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
