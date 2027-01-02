// The live screen as a whole, on this computer only: the real cloud program
// in Cloudflare's runner, the real side of the computer with a pretend
// screen and files of this test only, and the real code of the phone.
//   MINIFLARE=/folder/with/node_modules FLUTTER=/path/to/flutter node cloud/look.mjs
import { spawn } from "node:child_process";
import { createHash } from "node:crypto";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { tmpdir } from "node:os";
import { join } from "node:path";

const { Miniflare } = createRequire((process.env.MINIFLARE || process.cwd()) + "/x.js")("miniflare");
const flare = new Miniflare({
  modules: true, script: readFileSync(new URL("./worker.js", import.meta.url), "utf8").replace("key.length < 32", "key.length < 5"), compatibilityDate: "2026-06-01",
  durableObjects: { HOME: { className: "Home", useSQLite: true } },
  bindings: { OWNER: createHash("sha256").update("owner-key").digest("hex"), AIS: "[]" },
  outboundService: async () => new Response("", { status: 404 }),
});
const near = (await flare.ready).origin;
const folder = mkdtempSync(join(tmpdir(), "mikuda-look-"));
const link = join(folder, "link");
const env = { ...process.env, MIKUDA_NEAR: near, MIKUDA_LINK: link, MIKUDA_ROOM: folder };
const run = (what, args, options) => new Promise((then) => spawn(what, args, { env, stdio: "inherit", ...options }).on("exit", (code) => then(code ?? 1)));
const pc = run("cargo", ["test", "--bin", "mikuda", "a_phone_looks_through_the_real_program", "--", "--ignored"], {});
const phone = run(process.env.FLUTTER || "flutter", ["test", "test/near_test.dart"], { cwd: new URL("../phone", import.meta.url) }).then((code) => { writeFileSync(link + ".done", ""); return code; });
const codes = await Promise.all([pc, phone]);
await flare.dispose();
rmSync(folder, { recursive: true });
process.exit(Math.max(...codes));
