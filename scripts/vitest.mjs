// Vitest loads itself twice, and then finds no tests, when the working directory has a
// lowercase drive letter. VS Code terminals start that way. Use the real casing.
import { realpathSync } from "node:fs";
import { join } from "node:path";
import { pathToFileURL } from "node:url";

process.chdir(realpathSync.native(process.cwd()));
await import(pathToFileURL(join(process.cwd(), "node_modules/vitest/vitest.mjs")).href);
