import { describe, expect, it } from 'vitest';
import archPlugin from '@orgchrono/oxlint-plugin';

interface ReportedViolation {
  readonly message: string;
}

interface HarnessContext {
  readonly physicalFilename: string;
  readonly filename: string;
  readonly sourceCode: {
    readonly getAllComments: () => readonly { readonly value: string }[];
  };
  readonly report: (entry: { readonly message: string }) => void;
}

function createRuleHarness<V extends object>(
  rule: { readonly create: (ctx: HarnessContext) => V },
  physicalFilename: string,
  comments: readonly { readonly value: string }[] = [],
) {
  const reports: ReportedViolation[] = [];
  const visitors = rule.create({
    physicalFilename,
    filename: physicalFilename,
    sourceCode: {
      getAllComments: () => comments,
    },
    report: ({ message }: { readonly message: string }) => {
      reports.push({ message });
    },
  });
  return { visitors, reports };
}

describe('oxlint-panadiga-arch custom architectural plugin', () => {
  it('blocks unsafe type assertions and chained unknown casts while permitting as const', () => {
    const { visitors, reports } = createRuleHarness(
      archPlugin.rules['no-unsafe-type-cast'],
      'C:/repo/apps/desktop/src/viewmodels/useFoo.ts',
    );
    visitors.TSAsExpression?.({
      type: 'TSAsExpression',
      typeAnnotation: { type: 'TSUnknownKeyword' },
      expression: { type: 'Identifier', name: 'payload' },
    });
    visitors.TSAsExpression?.({
      type: 'TSAsExpression',
      typeAnnotation: {
        type: 'TSTypeReference',
        typeName: { type: 'Identifier', name: 'const' },
      },
      expression: { type: 'Identifier', name: 'MODES' },
    });

    expect(reports).toHaveLength(1);
    expect(reports[0].message).toContain('as unknown');
  });

  it('forbids let bindings, this expressions, and mutating array methods in FP layers', () => {
    const { visitors, reports } = createRuleHarness(
      archPlugin.rules['no-let-or-mutation'],
      'C:/repo/apps/desktop/src/components/Foo.tsx',
    );
    visitors.VariableDeclaration?.({ kind: 'let' });
    visitors.ThisExpression?.({ type: 'ThisExpression' });
    visitors.CallExpression?.({
      callee: {
        type: 'MemberExpression',
        computed: false,
        property: { type: 'Identifier', name: 'push' },
      },
    });

    expect(reports).toHaveLength(3);

    const boundaryCheck = createRuleHarness(
      archPlugin.rules['no-let-or-mutation'],
      'C:/repo/apps/desktop/src/components/ui/error-boundary.tsx',
    );
    boundaryCheck.visitors.ThisExpression?.({ type: 'ThisExpression' });
    expect(boundaryCheck.reports).toHaveLength(0);
  });

  it('permits let only inside FACTORY_LET_ALLOWLIST create* factory closures and blocks UI/other util let', () => {
    const utilCheck = createRuleHarness(
      archPlugin.rules['no-let-or-mutation'],
      'C:/repo/apps/desktop/src/utils/logger.ts',
    );
    const letDecl = {
      type: 'VariableDeclaration',
      kind: 'let',
      declarations: [{ type: 'VariableDeclarator', id: { type: 'Identifier', name: 'count' } }],
    };
    const factoryFn: Record<string, unknown> = {
      type: 'FunctionDeclaration',
      id: { type: 'Identifier', name: 'createCounter' },
      params: [],
    };
    const factoryBody = { type: 'BlockStatement', body: [letDecl], parent: factoryFn };
    factoryFn.body = factoryBody;
    const innerCallback = {
      type: 'ArrowFunctionExpression',
      params: [],
      parent: factoryFn,
    };
    const assignExpr = {
      type: 'AssignmentExpression',
      operator: '=',
      left: { type: 'Identifier', name: 'count' },
      parent: innerCallback,
    };
    const letDeclWithParent = { ...letDecl, parent: factoryBody };

    utilCheck.visitors.VariableDeclaration?.(letDeclWithParent);
    utilCheck.visitors.AssignmentExpression?.(assignExpr);
    expect(utilCheck.reports).toHaveLength(0);

    const nestedBlock = { type: 'BlockStatement', parent: factoryBody };
    utilCheck.visitors.VariableDeclaration?.({ ...letDecl, parent: nestedBlock });
    expect(utilCheck.reports).toHaveLength(1);

    const unallowlistedUtilCheck = createRuleHarness(
      archPlugin.rules['no-let-or-mutation'],
      'C:/repo/apps/desktop/src/utils/counter.ts',
    );
    unallowlistedUtilCheck.visitors.VariableDeclaration?.(letDeclWithParent);
    unallowlistedUtilCheck.visitors.AssignmentExpression?.(assignExpr);
    expect(unallowlistedUtilCheck.reports).toHaveLength(2);

    const componentCheck = createRuleHarness(
      archPlugin.rules['no-let-or-mutation'],
      'C:/repo/apps/desktop/src/components/BadWidget.tsx',
    );
    componentCheck.visitors.VariableDeclaration?.({ ...letDecl, parent: factoryBody });
    expect(componentCheck.reports).toHaveLength(1);
  });

  it('enforces strict MVVM unidirectional import DAG', () => {
    const componentCheck = createRuleHarness(
      archPlugin.rules['mvvm-strict-boundaries'],
      'C:/repo/apps/desktop/src/components/hdd/SampleCard.tsx',
    );
    componentCheck.visitors.ImportDeclaration?.({
      importKind: 'value',
      source: { value: '@/services/picoService' },
    });
    expect(componentCheck.reports).toHaveLength(1);
    expect(componentCheck.reports[0].message).toContain('MVVM boundary violation');

    const vmCheck = createRuleHarness(
      archPlugin.rules['mvvm-strict-boundaries'],
      'C:/repo/apps/desktop/src/viewmodels/useSampleVm.ts',
    );
    vmCheck.visitors.ImportDeclaration?.({
      importKind: 'value',
      source: { value: '@/services/picoService' },
    });
    expect(vmCheck.reports).toHaveLength(0);
  });

  it('flags hardcoded throw messages and fallback strings in translation calls', () => {
    const { visitors, reports } = createRuleHarness(
      archPlugin.rules['zero-hardcode'],
      'C:/repo/apps/desktop/src/viewmodels/nvram/nvramHelpers.ts',
    );
    visitors.ThrowStatement?.({
      argument: {
        type: 'NewExpression',
        arguments: [{ type: 'Literal', value: 'Hardcoded throw error text' }],
      },
    });
    visitors.CallExpression?.({
      callee: { type: 'Identifier', name: 't' },
      arguments: [
        { type: 'Literal', value: 'errors.demo' },
        { type: 'Literal', value: 'Inline fallback string' },
      ],
    });

    expect(reports).toHaveLength(2);
  });

  it('blocks browser globals outside adapters and rejects suppression/custom .d.ts files', () => {
    const globalCheck = createRuleHarness(
      archPlugin.rules['no-global-state-or-side-effects'],
      'C:/repo/apps/desktop/src/components/Foo.tsx',
    );
    globalCheck.visitors.Identifier?.({ name: 'window', parent: { type: 'MemberExpression', object: null } });
    expect(globalCheck.reports).toHaveLength(1);

    const disableToken = ['eslint', 'disable', 'next-line'].join('-');
    const suppressionCheck = createRuleHarness(
      archPlugin.rules['no-lint-suppression'],
      'C:/repo/apps/desktop/src/types/legacy.d.ts',
      [{ value: ` ${disableToken} no-explicit-any` }],
    );
    suppressionCheck.visitors.Program?.({ type: 'Program' });
    expect(suppressionCheck.reports).toHaveLength(2);
  });

  it('enforces explicit button type and CSS-variable-only inline styles in UI layers', () => {
    const { visitors, reports } = createRuleHarness(
      archPlugin.rules['ux-workbench-integrity'],
      'C:/repo/apps/desktop/src/components/SamplePanel.tsx',
    );

    visitors.JSXOpeningElement?.({
      type: 'JSXOpeningElement',
      name: { type: 'JSXIdentifier', name: 'button' },
      attributes: [],
    });
    visitors.JSXOpeningElement?.({
      type: 'JSXOpeningElement',
      name: { type: 'JSXIdentifier', name: 'button' },
      attributes: [
        {
          type: 'JSXAttribute',
          name: { type: 'JSXIdentifier', name: 'type' },
          value: { type: 'Literal', value: 'button' },
        },
      ],
    });
    const makeDivStyleNode = (key: Record<string, unknown>, value: string) => ({
      type: 'JSXOpeningElement',
      name: { type: 'JSXIdentifier', name: 'div' },
      attributes: [
        {
          type: 'JSXAttribute',
          name: { type: 'JSXIdentifier', name: 'style' },
          value: {
            type: 'JSXExpressionContainer',
            expression: {
              type: 'ObjectExpression',
              properties: [{ type: 'Property', computed: false, key, value: { type: 'Literal', value } }],
            },
          },
        },
      ],
    });
    visitors.JSXOpeningElement?.(makeDivStyleNode({ type: 'Identifier', name: 'color' }, 'red'));
    visitors.JSXOpeningElement?.(makeDivStyleNode({ type: 'Literal', value: '--split-left' }, '40%'));

    expect(reports).toHaveLength(2);
    expect(reports[0].message).toContain('<button>');
    expect(reports[1].message).toContain('CSS custom properties');
  });

  it('blocks make* top-level factories, unallowlisted service collections, useRef(new Set()), and aria-label template prose', () => {
    const factoryCheck = createRuleHarness(
      archPlugin.rules['no-global-state-or-side-effects'],
      'C:/repo/apps/desktop/src/services/fooService.ts',
    );
    factoryCheck.visitors.Program?.({
      body: [
        {
          type: 'VariableDeclaration',
          kind: 'const',
          declarations: [
            {
              type: 'VariableDeclarator',
              id: { type: 'Identifier', name: 'store' },
              init: { type: 'CallExpression', callee: { type: 'Identifier', name: 'makeFooStore' } },
            },
          ],
        },
      ],
    });
    factoryCheck.visitors.NewExpression?.({
      type: 'NewExpression',
      callee: { type: 'Identifier', name: 'Map' },
      parent: { type: 'Program' },
    });
    expect(factoryCheck.reports).toHaveLength(2);

    const hookCheck = createRuleHarness(
      archPlugin.rules['no-let-or-mutation'],
      'C:/repo/apps/desktop/src/hooks/useManagedTimeouts.ts',
    );
    hookCheck.visitors.CallExpression?.({
      type: 'CallExpression',
      callee: { type: 'Identifier', name: 'useRef' },
      arguments: [{ type: 'NewExpression', callee: { type: 'Identifier', name: 'Set' } }],
    });
    hookCheck.visitors.CallExpression?.({
      type: 'CallExpression',
      callee: {
        type: 'MemberExpression',
        computed: false,
        property: { type: 'Identifier', name: 'add' },
      },
    });
    expect(hookCheck.reports).toHaveLength(2);

    const ariaCheck = createRuleHarness(
      archPlugin.rules['zero-hardcode'],
      'C:/repo/apps/desktop/src/components/Sample.tsx',
    );
    ariaCheck.visitors.JSXAttribute?.({
      type: 'JSXAttribute',
      name: { type: 'JSXIdentifier', name: 'aria-label' },
      value: {
        type: 'JSXExpressionContainer',
        expression: {
          type: 'TemplateLiteral',
          quasis: [{ value: { raw: ' ' } }, { value: { raw: ' início' } }],
        },
      },
    });
    ariaCheck.visitors.JSXAttribute?.({
      type: 'JSXAttribute',
      name: { type: 'JSXIdentifier', name: 'aria-label' },
      value: { type: 'Literal', value: 'Fechar' },
    });
    expect(ariaCheck.reports).toHaveLength(2);

    const mutBypass = createRuleHarness(
      archPlugin.rules['no-let-or-mutation'],
      'C:/repo/apps/desktop/src/utils/foo.ts',
    );
    mutBypass.visitors.CallExpression?.({
      callee: {
        type: 'MemberExpression',
        computed: false,
        object: {
          type: 'MemberExpression',
          computed: false,
          property: { type: 'Identifier', name: 'push' },
        },
        property: { type: 'Identifier', name: 'call' },
      },
    });
    expect(mutBypass.reports).toHaveLength(1);

    const bypassGlobals = createRuleHarness(
      archPlugin.rules['no-global-state-or-side-effects'],
      'C:/repo/apps/desktop/src/utils/bar.ts',
    );
    bypassGlobals.visitors.CallExpression?.({
      callee: {
        type: 'MemberExpression',
        computed: true,
        object: { type: 'Identifier', name: 'Object' },
        property: { type: 'Literal', value: 'defineProperty' },
      },
    });
    bypassGlobals.visitors.Program?.({
      body: [
        {
          type: 'VariableDeclaration',
          kind: 'const',
          declarations: [
            {
              type: 'VariableDeclarator',
              id: { type: 'Identifier', name: 'holder' },
              init: {
                type: 'ObjectExpression',
                properties: [
                  {
                    type: 'Property',
                    value: { type: 'NewExpression', callee: { type: 'Identifier', name: 'Map' } },
                  },
                ],
              },
            },
          ],
        },
      ],
    });
    expect(bypassGlobals.reports).toHaveLength(2);
  });

  it('catches @ts-* comments, Reflect.defineProperty, template mutations, bind/collection.call, and .ts/dynamic imports', () => {
    const suppressCheck = createRuleHarness(
      archPlugin.rules['no-lint-suppression'],
      'C:/repo/apps/desktop/src/utils/foo.ts',
      [{ value: ' @ts-ignore reason' }, { value: ' @ts-expect-error keep' }, { value: ' @ts-nocheck' }],
    );
    suppressCheck.visitors.Program?.({});
    expect(suppressCheck.reports).toHaveLength(3);

    const mutBypass = createRuleHarness(
      archPlugin.rules['no-let-or-mutation'],
      'C:/repo/apps/desktop/src/utils/foo.ts',
    );
    mutBypass.visitors.CallExpression?.({
      callee: {
        type: 'MemberExpression',
        computed: true,
        property: {
          type: 'TemplateLiteral',
          expressions: [],
          quasis: [{ value: { raw: 'push', cooked: 'push' } }],
        },
      },
    });
    mutBypass.visitors.CallExpression?.({
      callee: {
        type: 'MemberExpression',
        computed: false,
        object: {
          type: 'MemberExpression',
          computed: false,
          property: { type: 'Identifier', name: 'set' },
        },
        property: { type: 'Identifier', name: 'bind' },
      },
    });
    expect(mutBypass.reports).toHaveLength(2);

    const reflectCheck = createRuleHarness(
      archPlugin.rules['no-global-state-or-side-effects'],
      'C:/repo/apps/desktop/src/utils/bar.ts',
    );
    for (const method of ['defineProperty', 'setPrototypeOf']) {
      reflectCheck.visitors.CallExpression?.({
        callee: {
          type: 'MemberExpression',
          computed: false,
          object: { type: 'Identifier', name: 'Reflect' },
          property: { type: 'Identifier', name: method },
        },
      });
    }
    expect(reflectCheck.reports).toHaveLength(2);

    const mvvmCheck = createRuleHarness(
      archPlugin.rules['mvvm-strict-boundaries'],
      'C:/repo/apps/desktop/src/viewmodels/useFoo.ts',
    );
    mvvmCheck.visitors.ImportDeclaration?.({
      type: 'ImportDeclaration',
      source: { value: '@/services/ipc.ts' },
    });
    mvvmCheck.visitors.ImportExpression?.({
      type: 'ImportExpression',
      source: { type: 'Identifier', name: 'dynamicTarget' },
    });
    expect(mvvmCheck.reports).toHaveLength(2);
  });

  it('blocks TSNonNullExpression (!) in production and single-word hardcoded JSX UI labels while permitting technical tokens', () => {
    const prodCast = createRuleHarness(
      archPlugin.rules['no-unsafe-type-cast'],
      'C:/repo/apps/desktop/src/services/picoService.ts',
    );
    prodCast.visitors.TSNonNullExpression?.({
      type: 'TSNonNullExpression',
      expression: { type: 'Identifier', name: 'maybePort' },
    });
    expect(prodCast.reports).toHaveLength(1);
    expect(prodCast.reports[0].message).toContain("Non-null assertion operator '!'");

    const testCast = createRuleHarness(
      archPlugin.rules['no-unsafe-type-cast'],
      'C:/repo/apps/desktop/src/services/picoService.test.ts',
    );
    testCast.visitors.TSNonNullExpression?.({
      type: 'TSNonNullExpression',
      expression: { type: 'Identifier', name: 'maybePort' },
    });
    expect(testCast.reports).toHaveLength(0);

    const uiHardcode = createRuleHarness(
      archPlugin.rules['zero-hardcode'],
      'C:/repo/apps/desktop/src/components/Header.tsx',
    );
    uiHardcode.visitors.JSXText?.({ type: 'JSXText', value: '  ONLINE  ' });
    uiHardcode.visitors.JSXExpressionContainer?.({
      type: 'JSXExpressionContainer',
      parent: { type: 'JSXElement' },
      expression: {
        type: 'ConditionalExpression',
        consequent: { type: 'Literal', value: 'READY' },
        alternate: { type: 'Literal', value: 'OFFLINE' },
      },
    });
    uiHardcode.visitors.JSXText?.({ type: 'JSXText', value: 'NORMAL' });
    uiHardcode.visitors.JSXText?.({ type: 'JSXText', value: 'MaxProductLBA' });
    expect(uiHardcode.reports).toHaveLength(2);

    const vmIpcCheck = createRuleHarness(
      archPlugin.rules['zero-hardcode'],
      'C:/repo/apps/desktop/src/viewmodels/usePicoVm.ts',
    );
    vmIpcCheck.visitors.CallExpression?.({
      callee: { type: 'Identifier', name: 'invokeCommandValidated' },
      arguments: [{ type: 'Literal', value: 'pico_get_status' }],
    });
    expect(vmIpcCheck.reports).toHaveLength(1);
    expect(vmIpcCheck.reports[0].message).toContain('invokeCommandValidated');
  });
});
