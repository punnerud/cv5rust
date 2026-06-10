/* tslint:disable */
/* eslint-disable */

export function adjust(data: Uint8Array, _w: number, _h: number, brightness: number, contrast: number, saturation: number): Uint8Array;

export function blur(data: Uint8Array, w: number, h: number, radius: number): Uint8Array;

/**
 * Detect faces; returns flat boxes [x, y, w, h, ...].
 */
export function detect_faces(data: Uint8Array, w: number, h: number): Int32Array;

export function edges(data: Uint8Array, w: number, h: number): Uint8Array;

/**
 * Click-to-erase: flood-select the object under (x, y) and inpaint it away.
 */
export function erase_object(data: Uint8Array, w: number, h: number, x: number, y: number, tolerance: number): Uint8Array;

/**
 * Returns the flood-selection mask without applying it (for previews).
 */
export function flood_mask(data: Uint8Array, w: number, h: number, x: number, y: number, tolerance: number): Uint8Array;

export function grayscale(data: Uint8Array, _w: number, _h: number): Uint8Array;

/**
 * Fill the masked region (`mask`: 1 byte per pixel, non-zero = fill).
 */
export function inpaint(data: Uint8Array, w: number, h: number, mask: Uint8Array): Uint8Array;

export function invert(data: Uint8Array, _w: number, _h: number): Uint8Array;

export function pixelate(data: Uint8Array, w: number, h: number, block: number): Uint8Array;

/**
 * Make the background transparent. `tolerance` ~10..80, `feather` in pixels.
 */
export function remove_background(data: Uint8Array, w: number, h: number, tolerance: number, feather: number): Uint8Array;

export function sepia(data: Uint8Array, _w: number, _h: number): Uint8Array;

export function sharpen(data: Uint8Array, w: number, h: number, amount: number): Uint8Array;

export type InitInput = RequestInfo | URL | Response | BufferSource | WebAssembly.Module;

export interface InitOutput {
    readonly memory: WebAssembly.Memory;
    readonly adjust: (a: number, b: number, c: number, d: number, e: number, f: number, g: number) => [number, number];
    readonly blur: (a: number, b: number, c: number, d: number, e: number) => [number, number];
    readonly detect_faces: (a: number, b: number, c: number, d: number) => [number, number];
    readonly edges: (a: number, b: number, c: number, d: number) => [number, number];
    readonly erase_object: (a: number, b: number, c: number, d: number, e: number, f: number, g: number) => [number, number];
    readonly flood_mask: (a: number, b: number, c: number, d: number, e: number, f: number, g: number) => [number, number];
    readonly grayscale: (a: number, b: number, c: number, d: number) => [number, number];
    readonly inpaint: (a: number, b: number, c: number, d: number, e: number, f: number) => [number, number];
    readonly invert: (a: number, b: number, c: number, d: number) => [number, number];
    readonly pixelate: (a: number, b: number, c: number, d: number, e: number) => [number, number];
    readonly remove_background: (a: number, b: number, c: number, d: number, e: number, f: number) => [number, number];
    readonly sepia: (a: number, b: number, c: number, d: number) => [number, number];
    readonly sharpen: (a: number, b: number, c: number, d: number, e: number) => [number, number];
    readonly __wbindgen_externrefs: WebAssembly.Table;
    readonly __wbindgen_malloc: (a: number, b: number) => number;
    readonly __wbindgen_free: (a: number, b: number, c: number) => void;
    readonly __wbindgen_start: () => void;
}

export type SyncInitInput = BufferSource | WebAssembly.Module;

/**
 * Instantiates the given `module`, which can either be bytes or
 * a precompiled `WebAssembly.Module`.
 *
 * @param {{ module: SyncInitInput }} module - Passing `SyncInitInput` directly is deprecated.
 *
 * @returns {InitOutput}
 */
export function initSync(module: { module: SyncInitInput } | SyncInitInput): InitOutput;

/**
 * If `module_or_path` is {RequestInfo} or {URL}, makes a request and
 * for everything else, calls `WebAssembly.instantiate` directly.
 *
 * @param {{ module_or_path: InitInput | Promise<InitInput> }} module_or_path - Passing `InitInput` directly is deprecated.
 *
 * @returns {Promise<InitOutput>}
 */
export default function __wbg_init (module_or_path?: { module_or_path: InitInput | Promise<InitInput> } | InitInput | Promise<InitInput>): Promise<InitOutput>;
