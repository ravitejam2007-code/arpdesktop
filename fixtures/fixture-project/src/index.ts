import { add, multiply } from "./math";

export function summarizeCalculation(x: number, y: number): string {
  return `sum=${add(x, y)}, product=${multiply(x, y)}`;
}
