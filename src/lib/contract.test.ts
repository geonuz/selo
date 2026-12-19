import { readFileSync } from 'node:fs'
import { describe, expect, it } from 'vitest'
import { COMMANDS } from './contract'

const source = (path: string) => readFileSync(new URL(`../../${path}`, import.meta.url), 'utf8')

describe('command contract', () => {
  const expected = Object.values(COMMANDS).sort()

  it('lists the commands the desktop shell lets through', () => {
    const list = source('src-tauri/src/lib.rs').match(/const COMMANDS: &\[&str\] = &\[([^\]]+)\]/)?.[1] ?? ''
    expect([...list.matchAll(/"(\w+)"/g)].map((m) => m[1]).sort()).toEqual(expected)
  })

  it('lists the commands the engine answers', () => {
    const arms = source('crates/cull-engine/src/commands.rs').matchAll(/^ {8}"(\w+)" => /gm)
    expect([...arms].map((m) => m[1]).sort()).toEqual(expected)
  })
})
