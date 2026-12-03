import { getFileInfo } from '../astUtils.mjs';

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

export const uxWorkbenchIntegrity = {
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
