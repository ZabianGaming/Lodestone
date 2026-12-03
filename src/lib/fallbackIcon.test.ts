import { describe, expect, test } from "vitest";
import { fallbackColor, initials } from "./fallbackIcon";

describe("initials", () => {
  test("skips filler words", () => expect(initials("Lord of the Rings")).toBe("LR"));
  test("single word", () => expect(initials("ubuntu")).toBe("U"));
  test("empty", () => expect(initials("")).toBe("?"));
  test("punctuation and digits", () => expect(initials("  0 A.D. ")).toBe("0A"));
});

describe("fallbackColor", () => {
  test("stable for an id", () => expect(fallbackColor("abc")).toBe(fallbackColor("abc")));
  test("only hue varies", () => {
    const a = fallbackColor("7b1c2f9e-0000-4000-8000-000000000001");
    const b = fallbackColor("1f00aa00-0000-4000-8000-0000000000ff");
    expect(a).toMatch(/^hsl\(\d+ /);
    expect(b).toMatch(/^hsl\(\d+ /);
    expect(a.replace(/^hsl\(\d+/, "")).toBe(b.replace(/^hsl\(\d+/, ""));
  });
});
