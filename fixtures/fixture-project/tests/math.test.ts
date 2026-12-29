import { add, multiply } from "../src/math";

export function runFixtureAssertions(): boolean {
  return add(2, 3) === 5 && multiply(2, 3) === 6;
}
