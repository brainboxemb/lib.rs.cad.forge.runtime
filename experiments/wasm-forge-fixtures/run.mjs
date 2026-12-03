// Disposable fixed-fixture parity runner, not an untrusted source sandbox.
import { readFileSync, writeFileSync } from "node:fs";
import { randomBytes } from "node:crypto";
import { isDeepStrictEqual } from "node:util";

const [modulePath, referencePath, evidencePath] = process.argv.slice(2);
const evidence = { engine: process.version, result: "failed", cases: [] };
function seed() {
    let n = 0;
    while (!n) n = randomBytes(4).readUInt32LE();
    return n;
}
try {
    const { forge, cases } = JSON.parse(readFileSync(referencePath, "utf8"));
    if (cases.length !== 32) throw new Error("Incomplete independent fixture set");
    evidence.forge = forge;
    const module = await WebAssembly.compile(readFileSync(modulePath));
    evidence.imports = WebAssembly.Module.imports(module);
    evidence.exports = WebAssembly.Module.exports(module);
    if (evidence.imports.length) throw new Error("Unexpected ambient imports");
    const actual = evidence.exports.filter(x => x.kind === "function").map(x => x.name).sort();
    const expected = ["forge_fixed_fixture", "forge_fixed_result_len", "forge_fixed_result_ptr"].sort();
    if (!isDeepStrictEqual(actual, expected)) throw new Error("Unexpected callable exports");
    for (const [index, fixture] of cases.entries()) {
        const { exports: ex } = await WebAssembly.instantiate(module, {});
        const started = performance.now();
        const status = ex.forge_fixed_fixture(index, seed());
        const length = ex.forge_fixed_result_len() >>> 0;
        const ptr = ex.forge_fixed_result_ptr() >>> 0;
        const memory = ex.memory.buffer;
        if (length > 2 * 1024 * 1024 || ptr > memory.byteLength || length > memory.byteLength - ptr)
            throw new Error("Invalid result buffer: " + fixture.name);
        const result = length ? JSON.parse(new TextDecoder("utf-8", { fatal: true }).decode(new Uint8Array(memory, ptr, length))) : null;
        const passed = status === 0 && result?.ok === true && isDeepStrictEqual(result.ir, fixture.expected_ir);
        evidence.cases.push({ name: fixture.name, status, passed, milliseconds: performance.now() - started,
            memory_bytes: memory.byteLength, result_bytes: length, ...(passed ? {} : { result }) });
        if (!passed) throw new Error("Forge IR mismatch or VM failure: " + fixture.name);
        if (ex.forge_fixed_fixture(index, seed()) !== 1) throw new Error("Instance reuse accepted");
        console.log("WASM IR verified: " + fixture.name);
    }
    const { exports: denied } = await WebAssembly.instantiate(module, {});
    if (denied.forge_fixed_fixture(32, seed()) !== 2) throw new Error("Unknown fixture accepted");
    evidence.result = "passed";
} catch (error) {
    evidence.error = String(error);
    console.error(evidence.error);
    process.exitCode = 1;
} finally {
    writeFileSync(evidencePath, JSON.stringify(evidence, null, 2));
}
