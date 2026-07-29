import { describe, it, expect } from "vitest";

// Minimal sanity test: verify vitest infrastructure works.
// Full TypeScript unit tests for normalizeMetadata / undo / canvas cache
// will be added in follow-up work if needed.

describe("vitest infrastructure", () => {
  it("runs successfully", () => {
    expect(1 + 1).toBe(2);
  });

  it("handles Uint8Array (core data type in app)", () => {
    const pixels = new Uint8Array([10, 20, 30]);
    expect(pixels.length).toBe(3);
    expect(pixels[1]).toBe(20);
  });
});
