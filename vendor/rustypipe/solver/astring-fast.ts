// lamp: astring builds its output with `output += piece`. QuickJS copies the whole string on each append,
// so writing YouTube's 4 MB player took ~9 minutes. Collect the pieces and join once instead.
import * as real from "./node_modules/astring/dist/astring.mjs";
export * from "./node_modules/astring/dist/astring.mjs";
export function generate(node: any, options?: any) {
  if (options && options.output) return real.generate(node, options);
  const parts: string[] = [];
  real.generate(node, Object.assign({}, options, { output: { write(s: string) { parts.push(s); } } }));
  return parts.join("");
}
