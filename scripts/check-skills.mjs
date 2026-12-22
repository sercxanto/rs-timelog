import assert from 'node:assert/strict'
import { execSync } from 'node:child_process'
import { existsSync, lstatSync, readFileSync, readdirSync, realpathSync } from 'node:fs'
import { join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'

const [specifier] = process.argv.slice(2)
assert.equal(process.argv.length, 3, 'Expected one Skills CLI package specifier')
assert.match(specifier, /^skills@\d+\.\d+\.\d+$/)

process.chdir(fileURLToPath(new URL('../', import.meta.url)))

const { version, skills } = JSON.parse(readFileSync('skills-lock.json', 'utf8'))
assert.equal(version, 2, 'Unsupported skills-lock.json version')
assert.ok(
  skills && typeof skills === 'object' && !Array.isArray(skills),
  'Expected a skills object in skills-lock.json',
)
assert.ok(skills['using-superpowers'], 'Missing Superpowers entry skill')
const names = Object.keys(skills).sort()
for (const root of ['.agents/skills', '.claude/skills']) {
  assert.ok(existsSync(root), `Missing skill directory: ${root}. Run mise run skills:install.`)
  assert.deepEqual(readdirSync(root).sort(), names, `Unexpected skill set in ${root}`)
}
for (const name of names) {
  const entry = skills[name]
  assert.match(name, /^[a-z0-9-]+$/)
  assert.equal(entry.source, 'obra/superpowers')
  assert.equal(entry.sourceType, 'github')
  assert.equal(entry.skillPath, `skills/${name}/SKILL.md`)
  assert.match(entry.commit, /^[a-f0-9]{40}$/)
  assert.match(entry.computedHash, /^[a-f0-9]{64}$/)
  const dir = `.agents/skills/${name}`
  const link = `.claude/skills/${name}`
  assert.ok(lstatSync(dir).isDirectory(), `Expected a directory: ${dir}`)
  for (const file of readdirSync(dir, { recursive: true, withFileTypes: true })) {
    assert.ok(
      file.isFile() || file.isDirectory(),
      `Unexpected file type: ${join(file.parentPath, file.name)}`,
    )
  }
  assert.ok(lstatSync(link).isSymbolicLink(), `Expected a symlink: ${link}`)
  assert.equal(realpathSync(link), realpathSync(dir), `Wrong link target: ${link}`)
  const content = readFileSync(`${dir}/SKILL.md`, 'utf8').replaceAll('\r\n', '\n')
  const header = content.match(/^---\n([\s\S]*?)\n---(?:\n|$)/)?.[1]
  assert.equal(header?.match(/^name: *(.+)$/m)?.[1], name, `Invalid skill name in ${dir}`)
}

// The platform shell resolves npx.cmd on Windows. The specifier is validated above.
let output
try {
  output = execSync(`npx --offline --yes ${specifier} list --project --json`, {
    encoding: 'utf8',
    stdio: ['ignore', 'pipe', 'inherit'],
  })
} catch {
  throw new Error('Could not run the cached Skills CLI. Run mise run skills:install.')
}

const rows = JSON.parse(output)
assert.ok(Array.isArray(rows), 'Expected an array from the Skills CLI')
assert.deepEqual(
  rows.map((row) => row?.name).sort(),
  names,
  'Unexpected skill set in Skills CLI output',
)
for (const { name, scope, status, path } of rows) {
  assert.equal(scope, 'project', `Unexpected scope for ${name}`)
  assert.equal(status, 'tracked', `Skill differs from lockfile: ${name}`)
  assert.equal(
    resolve(path),
    realpathSync(`.agents/skills/${name}`),
    `Unexpected installation path for ${name}`,
  )
}
console.log(`Verified ${names.length} locked Superpowers skills and Claude Code symlinks.`)
