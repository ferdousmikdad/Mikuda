// The real cloud program in Cloudflare's runner and the PC's side of
// Mikuda, on this computer only, with a pretend AI.
//   MINIFLARE=/folder/with/node_modules node cloud/together.mjs
import { spawn } from "node:child_process";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { createRequire } from "node:module";

const { Miniflare, Response } = createRequire((process.env.MINIFLARE || process.cwd()) + "/x.js")("miniflare");
// Each test has a cloud of its own.
async function run(name) {
  const flare = new Miniflare({
    modules: true, script: readFileSync(new URL("./worker.js", import.meta.url), "utf8").replace("key.length < 32", "key.length < 5"), compatibilityDate: "2026-06-01",
    durableObjects: { HOME: { className: "Home", useSQLite: true } },
    bindings: { OWNER: createHash("sha256").update("owner-key").digest("hex"), AIS: JSON.stringify([{ id: "DS", name: "DeepSeek", url: "https://ai.example/chat", model: "m", form: "openai" }]), AI_DS: "ds-key" },
    outboundService: async () => Response.json({ choices: [{ message: { content: "From the cloud" } }], usage: { total_tokens: 9 } }),
  });
  const near = (await flare.ready).origin;
  const test = spawn("cargo", ["test", "--bin", "mikuda", name, "--", "--ignored"], { env: { ...process.env, MIKUDA_NEAR: near }, stdio: "inherit" });
  const code = await new Promise((then) => test.on("exit", (code) => then(code ?? 1)));
  await flare.dispose();
  return code;
}
const codes = await Promise.all(["with_the_real_program", "two_computers_in_the_real_program"].map(run));
process.exit(Math.max(...codes));
