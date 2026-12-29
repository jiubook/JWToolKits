#!/usr/bin/env node
/**
 * bbcode-gradient.test.mjs —— 校验 BBCode 渐变生成器的纯算法核心。
 *
 * 网页本身为零依赖单文件，核心算法写在 <script id="gradient-core"> 中；
 * 这里把它抽出来在 Node 的 vm 里执行，不需要浏览器或 npm 依赖。
 *
 * 用法：node tests/bbcode-gradient.test.mjs
 * 退出码：0 = 全部通过，1 = 有失败
 */
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { dirname, join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import vm from 'node:vm'

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '..')
const PAGE = join(ROOT, 'webs', 'BBCodeGradient彩虹渐变文字生成器.html')

function loadCore () {
  const html = readFileSync(PAGE, 'utf8')
  const match = html.match(/<script id="gradient-core">([\s\S]*?)<\/script>/)
  if (!match) throw new Error('页面里找不到 gradient-core 脚本块')
  const context = vm.createContext({})
  vm.runInContext(match[1], context)
  if (!context.BBCodeGradient) throw new Error('核心脚本没有导出 BBCodeGradient')
  return context.BBCodeGradient
}

const core = loadCore()
let passed = 0
let failed = 0

function test (name, fn) {
  try {
    fn()
    passed += 1
    console.log(`  ✓ ${name}`)
  } catch (error) {
    failed += 1
    console.error(`  ✗ ${name}`)
    console.error(`    ${error.message}`)
  }
}

console.log(`\n● BBCode 渐变核心算法 (${PAGE.replace(ROOT + '/', '')})`)

test('normalizeHex 接受 3/6 位色彩并标准化为大写', () => {
  assert.equal(core.normalizeHex('#abc'), '#AABBCC')
  assert.equal(core.normalizeHex('  ff00aa '), '#FF00AA')
  assert.equal(core.normalizeHex('#12345'), null)
  assert.equal(core.normalizeHex('red'), null)
  assert.equal(core.normalizeHex(null), null)
})

test('sampleGradient 按色标位置做 RGB 插值，并钳制越界比例', () => {
  const stops = [
    { color: '#FF0000', pos: 0 },
    { color: '#00FF00', pos: 0.5 },
    { color: '#0000FF', pos: 1 }
  ]
  assert.equal(core.sampleGradient(stops, -1, 'rgb'), '#FF0000')
  assert.equal(core.sampleGradient(stops, 0, 'rgb'), '#FF0000')
  assert.equal(core.sampleGradient(stops, 0.25, 'rgb'), '#808000')
  assert.equal(core.sampleGradient(stops, 0.5, 'rgb'), '#00FF00')
  assert.equal(core.sampleGradient(stops, 0.75, 'rgb'), '#008080')
  assert.equal(core.sampleGradient(stops, 1, 'rgb'), '#0000FF')
  assert.equal(core.sampleGradient(stops, 2, 'rgb'), '#0000FF')
})

test('sampleGradient 会先按位置排序，不依赖传入顺序', () => {
  const stops = [
    { color: '#0000FF', pos: 1 },
    { color: '#00FF00', pos: 0.5 },
    { color: '#FF0000', pos: 0 }
  ]
  assert.equal(core.sampleGradient(stops, 0.25, 'rgb'), '#808000')
  assert.equal(core.sampleGradient(stops, 0.75, 'rgb'), '#008080')
})

test('sampleGradient 的 HSV 模式沿最短色相路径插值', () => {
  assert.equal(core.sampleGradient([
    { color: '#FF0000', pos: 0 },
    { color: '#00FF00', pos: 1 }
  ], 0.5, 'hsv'), '#FFFF00')
  assert.equal(core.sampleGradient([
    { color: '#FF0000', pos: 0 },
    { color: '#0000FF', pos: 1 }
  ], 0.5, 'hsv'), '#FF00FF')
})

test('buildCssGradient 输出按位置排序的 CSS 渐变', () => {
  const css = core.buildCssGradient([
    { color: '#0000FF', pos: 1 },
    { color: '#FF0000', pos: 0 },
    { color: '#00FF00', pos: 0.5 }
  ])
  assert.equal(css, 'linear-gradient(90deg, #FF0000 0%, #00FF00 50%, #0000FF 100%)')
})

test('reverseStops 反转颜色顺序并镜像色标位置', () => {
  const original = [
    { id: 'a', color: '#FFD319', pos: 0 },
    { id: 'b', color: '#FF901F', pos: 0.25 },
    { id: 'c', color: '#FF2975', pos: 1 }
  ]
  const reversed = core.reverseStops(original)
  assert.deepEqual(reversed.map((stop) => stop.id), ['c', 'b', 'a'])
  assert.deepEqual(reversed.map((stop) => stop.color), ['#FF2975', '#FF901F', '#FFD319'])
  assert.deepEqual(reversed.map((stop) => stop.pos), [0, 0.75, 1])
  assert.deepEqual(original.map((stop) => stop.color), ['#FFD319', '#FF901F', '#FF2975'])
  assert.deepEqual(
    core.reverseStops(reversed).map((stop) => ({ color: stop.color, pos: stop.pos })),
    original.map((stop) => ({ color: stop.color, pos: stop.pos }))
  )
})

test('buildCode 合并相邻同色字符，并在标签外保留换行', () => {
  const lines = [
    [
      { text: 'A', color: '#ff0000' },
      { text: 'B', color: '#ff0000' },
      { text: 'C', color: '#00ff00' }
    ],
    [],
    [{ text: ' ', color: '#000000' }],
    [{ text: 'D', color: '#0000ff' }]
  ]
  const expected = '[color=#FF0000]AB[/color][color=#00FF00]C[/color]\n\n \n[color=#0000FF]D[/color]'
  assert.equal(core.buildCode(lines, { format: 'bbcode' }), expected)
})

test('buildCode 在 HTML 模式下转义 & < >', () => {
  const code = core.buildCode([
    [{ text: '<&>', color: '#123456' }]
  ], { format: 'html' })
  assert.equal(code, '<color=#123456>&lt;&amp;&gt;</color>')
})

test('buildCode 对空输入返回空字符串', () => {
  assert.equal(core.buildCode([], { format: 'bbcode' }), '')
  assert.equal(core.buildCode([[]], { format: 'html' }), '')
})

console.log(`\n${failed === 0 ? '✓' : '✗'} ${passed} 项通过${failed ? `，${failed} 项失败` : ''}\n`)
process.exit(failed === 0 ? 0 : 1)
