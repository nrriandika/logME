// Rebuilds sample-vault/. Usage: npm run sample
import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync, rmSync, writeFileSync } from "node:fs";
import { writeSample } from "./lib/sample.mjs";

const vault = "sample-vault";
if (existsSync(`${vault}/logME`)) rmSync(`${vault}/logME`, { recursive: true });
mkdirSync(`${vault}/.obsidian`, { recursive: true });
writeFileSync(`${vault}/.obsidian/app.json`, "{}\n");
writeFileSync(
  `${vault}/Welcome.md`,
  "# Sample vault\n\nThe work described here is fictional. Open this folder in Obsidian or choose it in logME to try things out.\n\nlogME only changes files in the `logME` folder. This note is outside it.\n",
);
writeSample(vault, new Date(2027, 0, 13));
execFileSync("cargo", ["run", "-q", "-p", "logme-core", "--example", "generate_reviews", "--", vault, "2027-01-04", "2027-01-11"], { stdio: "inherit" });
