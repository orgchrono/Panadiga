import { getFileInfo } from '../astUtils.mjs';

export const noLintSuppression = {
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
