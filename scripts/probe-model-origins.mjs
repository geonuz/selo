#!/usr/bin/env node
// node scripts/probe-model-origins.mjs: is every model still downloadable from its origin?

import { readFileSync } from 'node:fs'

const { models } = JSON.parse(readFileSync(new URL('../models/manifest.json', import.meta.url), 'utf8'))
const ATTEMPTS = 3

async function probe({ file, url, size }) {
  for (let attempt = 1; ; attempt++) {
    try {
      const res = await fetch(url, { method: 'HEAD', redirect: 'follow', headers: { 'User-Agent': 'selo-model-probe/1.0' } })
      const length = Number(res.headers.get('content-length') ?? res.headers.get('x-linked-size') ?? NaN)
      if (res.status === 200 && length === size) return { ok: true, line: `ok      ${file} (${size} bytes)` }
      const why = res.status === 200 ? `${length} bytes instead of ${size}` : `HTTP ${res.status}`
      if (attempt === ATTEMPTS || res.status === 404) return { ok: false, line: `FAILED  ${file}: ${why} at ${new URL(url).origin}` }
    } catch (e) {
      if (attempt === ATTEMPTS) return { ok: false, line: `FAILED  ${file}: ${e.message}` }
    }
    await new Promise((resolve) => setTimeout(resolve, 2000 * attempt))
  }
}

const results = await Promise.all(models.map((m) => probe({ file: m.file, url: m.url, size: m.archive?.size ?? m.size })))
for (const { line } of results) console.log(line)
const failed = results.filter((r) => !r.ok).length
if (failed > 0) {
  console.error(`${failed} origin(s) unavailable`)
  process.exitCode = 1
}
