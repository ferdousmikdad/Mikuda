// The real cloud program in Cloudflare's runner and the phone's side of it,
// on this computer only, with a pretend AI.
//   MINIFLARE=/folder/with/node_modules FLUTTER=/path/to/flutter node cloud/phone.mjs
import { spawn } from "node:child_process";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { createRequire } from "node:module";

const { Miniflare, Response } = createRequire((process.env.MINIFLARE || process.cwd()) + "/x.js")("miniflare");
const owner = "a".repeat(64);
const flare = new Miniflare({
  modules: true, script: readFileSync(new URL("./worker.js", import.meta.url), "utf8"), compatibilityDate: "2026-06-01",
  durableObjects: { HOME: { className: "Home", useSQLite: true } },
  bindings: { OWNER: createHash("sha256").update(owner).digest("hex"), AIS: JSON.stringify([{ id: "DS", name: "DeepSeek", url: "https://ai.example/chat", model: "m", form: "openai" }]), AI_DS: "ds-key" },
  outboundService: async () => Response.json({ choices: [{ message: { content: "From the cloud" } }], usage: { total_tokens: 9 } }),
});
const near = (await flare.ready).origin;
const test = spawn(process.env.FLUTTER || "flutter", ["test", "test/core_test.dart", "test/worker_test.dart", "-j", "1"], { cwd: new URL("../phone", import.meta.url), env: { ...process.env, MIKUDA_NEAR: near, MIKUDA_OWNER: owner }, stdio: "inherit" });
test.on("exit", async (code) => { await flare.dispose(); process.exit(code ?? 1); });
