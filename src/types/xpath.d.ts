declare module 'xpath' {
  function select(expression: string, node: Node): Node[];
  function select1(expression: string, node: Node): Node | undefined;
  function evaluate(expression: string, node: Node, resolver?: XPathNSResolver | null, type?: number, result?: XPathResult | null): XPathResult;
  function useNamespaces(namespaces: Record<string, string>): (expression: string, node: Node) => Node[];
  
  export = { select, select1, evaluate, useNamespaces };
  export { select, select1, evaluate, useNamespaces };
}
