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
function matches(fixture, result) {
    if (!result) return false;
    const expected = fixture.expected;
    switch (fixture.kind) {
        case "diagnostic":
            return result.ok === false && result.diagnostic?.code === expected.code &&
                result.diagnostic?.location?.line === expected.line &&
                result.diagnostic?.location?.path === expected.path;
        case "ast": return isDeepStrictEqual(result, expected);
        case "unicode":
            return result.ok === true && result.log?.text.includes(expected.log) &&
                result.log.truncated === false &&
                result.ir?.parameters?.some(p => p.name === expected.parameter);
        case "output":
            return result.ok === true && result.log?.text.length === expected.length &&
                result.log.truncated === expected.truncated && /^x+$/.test(result.log.text);
        default: return result.ok === true && isDeepStrictEqual(result.ir, fixture.expected_ir);
    }
}
try {
    const { forge, case_names, cases, capability_cases = [], resource_cases = [] } = JSON.parse(readFileSync(referencePath, "utf8"));
    if (!Array.isArray(case_names) || !case_names.length ||
        case_names.some(n => typeof n !== "string") ||
        new Set(case_names).size !== case_names.length ||
        !Array.isArray(cases) ||
        !isDeepStrictEqual(cases.map(c => c.name), case_names))
        throw new Error("Incomplete independent fixture identities");
    if (!Array.isArray(capability_cases) || capability_cases.length > 1 ||
        capability_cases.some(c => c.name !== "python_host_capabilities" || c.kind !== "ast"))
        throw new Error("Unexpected extra fixed fixture");
    const resourceNames = ["python_fuel", "python_epoch", "python_memory", "python_recursion"];
    if (!Array.isArray(resource_cases) || (resource_cases.length !== 0 &&
        (capability_cases.length !== 1 || !isDeepStrictEqual(resource_cases.map(c => c.name), resourceNames) ||
         resource_cases.some(c => c.kind !== "resource")))) throw new Error("Unexpected resource fixtures");
    evidence.deferred_resource_cases = resource_cases.length;
    evidence.forge = forge;
    evidence.deferred_capability_cases = capability_cases.length;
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
        const passed = status === 0 && matches(fixture, result);
        evidence.cases.push({ name: fixture.name, status, passed, milliseconds: performance.now() - started,
            memory_bytes: memory.byteLength, result_bytes: length, ...(passed ? {} : { result }) });
        if (!passed) throw new Error("Forge IR mismatch or VM failure: " + fixture.name);
        if (ex.forge_fixed_fixture(index, seed()) !== 1) throw new Error("Instance reuse accepted");
        console.log("WASM fixture verified: " + fixture.name);
    }
    const { exports: denied } = await WebAssembly.instantiate(module, {});
    if (denied.forge_fixed_fixture(cases.length + capability_cases.length + resource_cases.length, seed()) !== 2) throw new Error("Unknown fixture accepted");
    evidence.result = "passed";
} catch (error) {
    evidence.error = String(error);
    console.error(evidence.error);
    process.exitCode = 1;
} finally {
    writeFileSync(evidencePath, JSON.stringify(evidence, null, 2));
}
