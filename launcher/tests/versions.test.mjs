import assert from 'node:assert/strict'
import { readFileSync, readdirSync } from 'node:fs'
import test from 'node:test'

// One version everywhere a release names it (UPSTREAM.md "After merging"; build-release.ps1 checks
// part of this list on Windows only), and every whats-new file's newest entry built on it.
const root = new URL('../../', import.meta.url)
// (Line ends as LF: a Windows checkout may give CRLF.)
const read = path => readFileSync(new URL(path, root), 'utf8').replace(/\r\n/g, '\n')

function lockVersion(path, name) {
  const lock = read(path)
  const at = lock.indexOf(`\nname = "${name}"\nversion = "`)
  assert.notEqual(at, -1, `${path}: no package ${name}`)
  return lock.slice(at).match(/\nversion = "([^"]+)"/)[1]
}

test('every place a release names its version agrees', () => {
  const places = {
    'launcher/src-tauri/Cargo.toml': read('launcher/src-tauri/Cargo.toml').match(/^version = "([^"]+)"/m)[1],
    'launcher/src-tauri/Cargo.lock': lockVersion('launcher/src-tauri/Cargo.lock', 'larp-launcher'),
    'launcher/src-tauri/tauri.conf.json': JSON.parse(read('launcher/src-tauri/tauri.conf.json')).version,
    'launcher/package.json': JSON.parse(read('launcher/package.json')).version,
    'CHANGELOG.md': read('CHANGELOG.md').match(/^## (\d+\.\d+\.\d+)/m)[1],
    'apps/larp/Cargo.toml': read('apps/larp/Cargo.toml').match(/^version = "([^"]+)"/m)[1],
    'Cargo.lock (larp)': lockVersion('Cargo.lock', 'larp'),
  }
  const versions = new Set(Object.values(places))
  assert.equal(versions.size, 1, `versions differ: ${JSON.stringify(places, null, 2)}`)
})

test('each whats-new language starts with the same newest version, built on the release', () => {
  const release = read('apps/larp/Cargo.toml').match(/^version = "([^"]+)"/m)[1]
  const dir = new URL('whats-new/', root)
  const files = readdirSync(dir).filter(f => f.endsWith('.md') && f !== 'README.md')
  assert.ok(files.length >= 21, `only ${files.length} languages`)
  const newest = Object.fromEntries(files.map(f => [f, read(`whats-new/${f}`).match(/^## (\S+)/m)?.[1]]))
  assert.equal(new Set(Object.values(newest)).size, 1, `newest entries differ: ${JSON.stringify(newest, null, 2)}`)
  const top = newest['en.md']
  assert.ok(top === release || top.startsWith(`${release}.`), `whats-new ${top} is not built on ${release}`)
})
