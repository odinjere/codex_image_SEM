import { beforeEach, describe, expect, it, vi } from "vitest";

// The bridge must talk to the Tauri v2 modules: `invoke` lives in
// `@tauri-apps/api/core` and the dialogs in `@tauri-apps/plugin-dialog`.
const invoke = vi.fn();
const open = vi.fn();
const save = vi.fn();

vi.mock("@tauri-apps/api/core", () => ({ invoke }));
vi.mock("@tauri-apps/plugin-dialog", () => ({ open, save }));

const Bridge = await import("./tauri-bridge");

beforeEach(() => {
  invoke.mockReset();
  open.mockReset();
  save.mockReset();
});

describe("tauri-bridge (Tauri v2)", () => {
  it("opens a single image through the dialog plugin with the supported extensions", async () => {
    open.mockResolvedValue("/data/sample.dm3");

    await expect(Bridge.openFileDialog()).resolves.toBe("/data/sample.dm3");
    expect(open).toHaveBeenCalledWith({
      multiple: false,
      filters: [{ name: "Images", extensions: ["tif", "tiff", "png", "jpg", "jpeg", "dm3"] }],
    });
  });

  it("returns null when the open dialog is cancelled", async () => {
    open.mockResolvedValue(null);
    await expect(Bridge.openFileDialog()).resolves.toBeNull();
  });

  it("saves CSV and images through the dialog plugin", async () => {
    save.mockResolvedValueOnce("/out/m.csv").mockResolvedValueOnce(null);

    await expect(Bridge.saveCsvDialog()).resolves.toBe("/out/m.csv");
    await expect(Bridge.saveImageDialog("img.png")).resolves.toBeNull();
    expect(save).toHaveBeenNthCalledWith(1, { filters: [{ name: "CSV", extensions: ["csv"] }] });
    expect(save).toHaveBeenNthCalledWith(2, expect.objectContaining({ defaultPath: "img.png" }));
  });

  it("uses the unified open_image command", async () => {
    invoke.mockResolvedValue({ width: 1, height: 1, pixels: [0] });

    await Bridge.openImage("/data/sample.tif");
    expect(invoke).toHaveBeenCalledWith("open_image", { path: "/data/sample.tif" });
  });

  it("serializes Uint8Array pixels as plain arrays", async () => {
    invoke.mockResolvedValue({});

    await Bridge.getHistogram(new Uint8Array([1, 2, 3]));
    expect(invoke).toHaveBeenCalledWith("get_histogram", { pixels: [1, 2, 3] });
  });
});
