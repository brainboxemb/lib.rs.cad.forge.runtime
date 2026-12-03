// Fixed trusted fixture only. This is not a production sandbox runner.
import { readFileSync, writeFileSync } from "node:fs";
import { randomBytes } from "node:crypto";

const [modulePath, evidencePath] = process.argv.slice(2);
const evidence = { engine: process.version, result: "failed", imports: null, exports: null, cases: [] };
try {
    const module = await WebAssembly.compile(readFileSync(modulePath));
    evidence.imports = WebAssembly.Module.imports(module);
    evidence.exports = WebAssembly.Module.exports(module);
    if (evidence.imports.length !== 0) throw new Error("Unexpected ambient module imports");
    const functions = evidence.exports.filter(entry => entry.kind === "function").map(entry => entry.name);
    if (functions.length !== 1 || functions[0] !== "forge_fixed_bootstrap") {
        throw new Error("Unexpected callable exports");
    }
    for (let i = 0; i < 2; i++) {
        const instance = await WebAssembly.instantiate(module, {});
        let seed = 0;
        while (seed === 0) seed = randomBytes(4).readUInt32LE();
        const started = performance.now();
        const status = instance.exports.forge_fixed_bootstrap(seed);
        evidence.cases.push({ status, milliseconds: performance.now() - started,
            memory_bytes: instance.exports.memory?.buffer.byteLength ?? null });
        if (status !== 0) throw new Error("Fixed bootstrap returned " + status);
    }
    evidence.result = "passed";
} catch (error) {
    evidence.error = String(error);
    process.exitCode = 1;
} finally {
    writeFileSync(evidencePath, JSON.stringify(evidence, null, 2));
}
