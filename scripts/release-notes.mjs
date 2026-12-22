#!/usr/bin/env node
// node scripts/release-notes.mjs <version>: the CHANGELOG.md section of a version, one line per bullet.

import { readFileSync } from 'node:fs'

const version = process.argv[2]
const changelog = readFileSync(new URL('../CHANGELOG.md', import.meta.url), 'utf8').replaceAll('\r\n', '\n')
const section = changelog.split(/^## /m).find((s) => s.split(/\s/, 1)[0] === version)
if (!section) {
  console.error(`CHANGELOG.md has no section for ${version}`)
  process.exit(1)
}
const body = section.slice(section.indexOf('\n')).trim()
console.log(body.replace(/([^\n])\n[ \t]*(?=[^\s#<*-])/g, '$1 '))
