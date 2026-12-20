import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { lstatSync, readFileSync, readdirSync, realpathSync } from "node:fs";

// Match skills@1.11.0's folder hash for regular files. Recheck when updating the CLI.
function folderHash(root) {
  const paths = [];
  function collect(prefix) {
    for (const entry of readdirSync(root + prefix, { withFileTypes: true })) {
      if (entry.name === "metadata.json") continue;
      const path = prefix + entry.name;
      if (entry.isDirectory()) {
        if (![".git", "__pycache__", "__pypackages__"].includes(entry.name))
          collect(path + "/");
      } else {
        assert.ok(entry.isFile(), `Unexpected file type: ${root}${path}`);
        paths.push(Buffer.from(path));
      }
    }
  }
  collect("");
  const hash = createHash("sha256");
  for (const path of paths.sort(Buffer.compare)) {
    let bytes = readFileSync(root + path);
    if (!bytes.includes(0) && bytes.includes("\r\n")) {
      bytes = Buffer.from(
        bytes.toString("latin1").replaceAll("\r\n", "\n"),
        "latin1",
      );
    }
    hash.update(path).update(`\0${bytes.length}\0`).update(bytes);
  }
  return hash.digest("hex");
}

const { version, skills } = JSON.parse(
  readFileSync("skills-lock.json", "utf8"),
);
assert.equal(version, 2, "Unsupported skills-lock.json version");
assert.ok(skills?.["using-superpowers"], "Missing Superpowers entry skill");
const names = Object.keys(skills).sort();
for (const root of [".agents/skills", ".claude/skills"]) {
  assert.deepEqual(
    readdirSync(root).sort(),
    names,
    `Unexpected skill set in ${root}`,
  );
}
for (const name of names) {
  const entry = skills[name];
  assert.match(name, /^[a-z0-9-]+$/);
  assert.equal(entry.source, "obra/superpowers");
  assert.equal(entry.sourceType, "github");
  assert.equal(entry.skillPath, `skills/${name}/SKILL.md`);
  assert.match(entry.commit, /^[a-f0-9]{40}$/);
  const dir = `.agents/skills/${name}`;
  const link = `.claude/skills/${name}`;
  assert.ok(lstatSync(dir).isDirectory(), `Expected a directory: ${dir}`);
  assert.ok(lstatSync(link).isSymbolicLink(), `Expected a symlink: ${link}`);
  assert.equal(
    realpathSync(link),
    realpathSync(dir),
    `Wrong link target: ${link}`,
  );
  const content = readFileSync(`${dir}/SKILL.md`, "utf8").replaceAll(
    "\r\n",
    "\n",
  );
  const header = content.match(/^---\n([\s\S]*?)\n---(?:\n|$)/)?.[1];
  assert.equal(
    header?.match(/^name: *(.+)$/m)?.[1],
    name,
    `Invalid skill name in ${dir}`,
  );
  assert.equal(
    folderHash(dir + "/"),
    entry.computedHash,
    `Content differs from lockfile: ${dir}`,
  );
}
console.log(
  `Verified ${names.length} locked Superpowers skills and Claude Code symlinks.`,
);
