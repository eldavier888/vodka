import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'

// Run-Pascal.cmd and apps/larp's bundled_defaults() both set the GTX 10 values:
// the first for a release zip, the second for a source build. A value one of
// them changes must not drift from the other's.
const read = path => readFileSync(new URL(path, import.meta.url), 'utf8')

function scriptValues() {
  const values = new Map()
  for (const [, name, value] of read('../../Run-Pascal.cmd').matchAll(/^set "(LARP_[A-Z0-9_]+)=([^"%]*)"\s*$/gm)) {
    values.set(name, value)
  }
  return values
}

function bundledValues() {
  const main = read('../../apps/larp/src/main.rs')
  const body = main.slice(main.indexOf('fn bundled_defaults()'), main.indexOf('/// What [`bundled_defaults`] set'))
  assert.ok(body.length > 0, 'bundled_defaults() not found in main.rs')
  const values = new Map()
  for (const [, name, value] of body.matchAll(/\("(LARP_[A-Z0-9_]+)", "([^"]*)"\)/g)) values.set(name, value)
  for (const [, name, value] of body.matchAll(/defaults\.push\(\("(LARP_[A-Z0-9_]+)", "([^"]*)"\.into\(\)/g)) values.set(name, value)
  return values
}

test('Run-Pascal.cmd and bundled_defaults agree on every GTX 10 value both set', () => {
  const script = scriptValues()
  const bundled = bundledValues()
  // The values the source build sets for the GTX 10 patch.
  for (const name of ['LARP_AMBIENT', 'LARP_AMBIENT_ASIDE', 'LARP_SKIP_PIPELINES', 'LARP_SKIP_SHADOW_MESH', 'LARP_FG_TURN_RESET']) {
    assert.ok(bundled.has(name), `bundled_defaults no longer sets ${name}`)
    assert.ok(script.has(name), `Run-Pascal.cmd no longer sets ${name}`)
  }
  for (const [name, value] of bundled) {
    if (script.has(name)) assert.equal(script.get(name), value, name)
  }
})
