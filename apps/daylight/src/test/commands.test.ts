import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { COMMANDS } from "../backend/TauriBackend";

/** The Rust side registers exactly the commands the TS client invokes. */
describe("Tauri command parity", () => {
  it("every COMMANDS entry is a #[tauri::command] in src-tauri/src/commands.rs and registered in lib.rs", () => {
    const rs = readFileSync(resolve(__dirname, "../../src-tauri/src/commands.rs"), "utf8");
    const main = readFileSync(resolve(__dirname, "../../src-tauri/src/lib.rs"), "utf8");
    for (const c of COMMANDS) {
      expect(rs, `commands.rs defines ${c}`).toMatch(new RegExp(`pub async fn ${c}\\(`));
      expect(main, `lib.rs registers ${c}`).toMatch(new RegExp(`commands::${c}\\b`));
    }
    const defined = Array.from(rs.matchAll(/pub async fn (\w+)\(/g)).map((m) => m[1]);
    expect(defined.sort()).toEqual([...COMMANDS].sort());
  });
});
