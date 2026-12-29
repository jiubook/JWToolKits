<script setup>
import { computed, onBeforeUnmount, onMounted, ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { getCurrentWebview } from '@tauri-apps/api/webview'

const ffmpeg = ref({ ok: false, path: '', ffprobe: '' })
const track = ref(null)
const speed = ref('1.25')
const keepPitch = ref(true)
const running = ref(false)
const percent = ref(0)
const seconds = ref(0)
const total = ref(0)
const stage = ref('')
const error = ref('')
const result = ref(null)
const dragging = ref(false)

const presets = ['0.1', '0.5', '0.8', '1.0', '1.25', '1.5', '2.0', '4.0', '10.0']
const speedNum = computed(() => Number(speed.value))
const speedValid = computed(
  () => Number.isFinite(speedNum.value) && speedNum.value >= 0.1 && speedNum.value <= 10
)
const canRun = computed(() => ffmpeg.value.ok && !!track.value && speedValid.value && !running.value)
const speedLabel = computed(() =>
  speedValid.value ? `${Number(speedNum.value.toFixed(2))}×` : '—'
)

function fmtTime(sec) {
  if (!Number.isFinite(sec) || sec < 0) return '--:--'
  const m = Math.floor(sec / 60)
  const s = Math.floor(sec % 60)
  return `${String(m).padStart(2, '0')}:${String(s).padStart(2, '0')}`
}

function clearOutput() {
  error.value = ''
  result.value = null
  percent.value = 0
  seconds.value = 0
}

async function selectPath(path) {
  if (!path || running.value) return
  clearOutput()
  stage.value = '正在读取音频信息…'
  try {
    const info = await invoke('probe_file', { path })
    track.value = info
    total.value = info.duration
    stage.value = ''
  } catch (e) {
    track.value = null
    total.value = 0
    stage.value = ''
    error.value = String(e)
  }
}

async function pick() {
  if (running.value) return
  try {
    const path = await invoke('pick_file')
    if (path) await selectPath(path)
  } catch (e) {
    error.value = String(e)
  }
}

async function start() {
  if (!canRun.value) return
  clearOutput()
  running.value = true
  total.value = track.value.duration
  stage.value = '正在处理…'
  try {
    const res = await invoke('start_convert', {
      path: track.value.path,
      speed: speedNum.value,
      pitch: !keepPitch.value
    })
    result.value = res
    percent.value = 100
    seconds.value = res.duration
    stage.value = '完成'
  } catch (e) {
    const msg = String(e)
    if (msg.includes('已取消')) {
      stage.value = '已取消'
      percent.value = 0
    } else {
      error.value = msg
      stage.value = '失败'
    }
  } finally {
    running.value = false
  }
}

async function cancel() {
  if (!running.value) return
  try {
    await invoke('cancel_convert')
  } catch (e) {
    error.value = String(e)
  }
}

async function reveal() {
  if (!result.value) return
  try {
    await invoke('reveal_file', { path: result.value.output })
  } catch (e) {
    error.value = String(e)
  }
}

let stopDrag = null
let stopProgress = null

onMounted(async () => {
  try {
    ffmpeg.value = await invoke('ffmpeg_status')
  } catch {
    ffmpeg.value = { ok: false, path: '', ffprobe: '' }
  }

  stopProgress = await listen('convert-progress', (event) => {
    const payload = event.payload
    percent.value = payload.percent
    seconds.value = payload.seconds
    if (payload.total > 0) total.value = payload.total
  })

  stopDrag = await getCurrentWebview().onDragDropEvent((event) => {
    if (event.payload.type === 'enter' || event.payload.type === 'over') {
      dragging.value = true
    } else if (event.payload.type === 'drop') {
      dragging.value = false
      const path = event.payload.paths && event.payload.paths[0]
      if (path) selectPath(path)
    } else {
      dragging.value = false
    }
  })
})

onBeforeUnmount(() => {
  if (stopDrag) stopDrag()
  if (stopProgress) stopProgress()
})
</script>

<template>
  <main class="app">
    <header class="head">
      <div class="eyebrow">FFMPEG · VUE + RUST</div>
      <h1>音频<em>倍速</em></h1>
      <div class="engine" :class="ffmpeg.ok ? 'ok' : 'bad'">
        <span class="dot" aria-hidden="true"></span>
        <span v-if="ffmpeg.ok">ffmpeg 已就绪 · <code>{{ ffmpeg.path }}</code></span>
        <span v-else>未找到 ffmpeg，请安装后加入 PATH</span>
      </div>
    </header>

    <section
      class="dropzone"
      :class="{ dragging, filled: !!track }"
      role="button"
      tabindex="0"
      aria-label="拖入歌曲或点击选择文件"
      @click="pick"
      @keydown.enter.prevent="pick"
      @keydown.space.prevent="pick"
    >
      <template v-if="track">
        <div class="file-name">{{ track.name }}</div>
        <div class="file-meta">
          {{ fmtTime(track.duration) }} · {{ track.ext }} · {{ track.sample_rate }} Hz
        </div>
      </template>
      <template v-else>
        <div class="drop-icon" aria-hidden="true">＋</div>
        <div class="drop-title">拖入歌曲，或点击选择</div>
        <div class="drop-hint">mp3 / flac / wav / m4a / ogg / opus…</div>
      </template>
    </section>

    <section class="panel">
      <div class="row-label">
        <label for="speed">倍速</label>
        <span class="speed-readout">{{ speedLabel }}</span>
      </div>

      <div class="speed-row">
        <input
          id="speed"
          v-model="speed"
          class="speed-input"
          type="number"
          min="0.1"
          max="10"
          step="0.05"
          inputmode="decimal"
        />
        <div class="presets">
          <button
            v-for="p in presets"
            :key="p"
            type="button"
            :class="{ active: Number(speed) === Number(p) }"
            @click="speed = p"
          >
            {{ p }}
          </button>
        </div>
      </div>
      <p class="hint">范围 0.1–10.0；超过 2 倍会自动串联多段 atempo，极端倍速音质会有损。</p>

      <label class="toggle">
        <input v-model="keepPitch" type="checkbox" />
        <span class="box" aria-hidden="true"></span>
        <span class="toggle-text">
          <b>保持音高</b>
          <em>{{ keepPitch ? '速度变化，音高不变（atempo）' : '音高跟随速度变化（夜核 / 鬼畜效果）' }}</em>
        </span>
      </label>
    </section>

    <section class="actions">
      <button class="primary" type="button" :disabled="!canRun" @click="start">
        {{ running ? '处理中…' : '开始转换' }}
      </button>
      <button class="ghost" type="button" :disabled="!running" @click="cancel">取消</button>
    </section>

    <section v-if="running || percent > 0" class="progress" aria-live="polite">
      <div class="bar">
        <div class="fill" :style="{ width: Math.max(percent, 2) + '%' }"></div>
      </div>
      <div class="progress-meta">
        <span>{{ stage }}</span>
        <span>{{ Math.round(percent) }}% · {{ fmtTime(seconds) }} / {{ fmtTime(total) }}</span>
      </div>
    </section>

    <section v-if="result" class="result">
      <div class="result-title">输出文件</div>
      <div class="result-path" :title="result.output">{{ result.output }}</div>
      <button class="ghost" type="button" @click="reveal">在文件夹中显示</button>
    </section>

    <p v-if="error" class="error">{{ error }}</p>
  </main>
</template>

<style scoped>
.app {
  height: 100%;
  padding: 2.2rem 2rem 2rem;
  display: flex;
  flex-direction: column;
  gap: 1.2rem;
  max-width: 820px;
  margin: 0 auto;
  overflow-y: auto;
}

.head {
  display: flex;
  flex-direction: column;
  gap: 0.35rem;
}

.eyebrow {
  font-size: 0.66rem;
  letter-spacing: 0.22em;
  text-transform: uppercase;
  color: var(--text-dim);
}

h1 {
  font-family: var(--serif);
  font-size: 2.1rem;
  font-weight: 400;
  line-height: 1.1;
}

h1 em {
  font-style: italic;
  color: var(--accent);
}

.engine {
  display: flex;
  align-items: center;
  gap: 0.45rem;
  font-size: 0.72rem;
  color: var(--text-muted);
  overflow: hidden;
  white-space: nowrap;
  text-overflow: ellipsis;
}

.engine code {
  color: var(--text-dim);
}

.dot {
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background: var(--danger);
  flex: none;
}

.engine.ok .dot {
  background: var(--ok);
}

.dropzone {
  border: 1px dashed var(--line);
  background: var(--surface);
  padding: 2rem 1.5rem;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 0.4rem;
  min-height: 150px;
  text-align: center;
  transition: border-color 0.2s ease, background 0.2s ease;
  border-radius: 2px;
}

.dropzone:hover,
.dropzone.dragging {
  border-color: var(--accent);
  background: var(--accent-dim);
}

.dropzone.filled {
  min-height: 110px;
}

.drop-icon {
  font-size: 1.6rem;
  color: var(--text-dim);
  line-height: 1;
}

.drop-title {
  font-size: 0.9rem;
  color: var(--text);
}

.drop-hint {
  font-size: 0.7rem;
  color: var(--text-dim);
  letter-spacing: 0.05em;
}

.file-name {
  font-size: 1rem;
  color: var(--text);
  word-break: break-all;
}

.file-meta {
  font-size: 0.72rem;
  color: var(--text-muted);
  letter-spacing: 0.05em;
}

.panel {
  border: 1px solid var(--line);
  background: var(--surface);
  padding: 1.1rem 1.2rem 1.2rem;
  display: flex;
  flex-direction: column;
  gap: 0.7rem;
}

.row-label {
  display: flex;
  align-items: baseline;
  justify-content: space-between;
}

.row-label label {
  font-size: 0.72rem;
  letter-spacing: 0.18em;
  text-transform: uppercase;
  color: var(--text-muted);
}

.speed-readout {
  font-family: var(--serif);
  font-size: 1.25rem;
  color: var(--accent);
}

.speed-row {
  display: flex;
  gap: 0.8rem;
  align-items: center;
  flex-wrap: wrap;
}

.speed-input {
  width: 96px;
  background: var(--bg);
  border: 1px solid var(--line);
  padding: 0.45rem 0.6rem;
  font-size: 1rem;
  font-family: var(--mono);
  border-radius: 2px;
}

.speed-input:focus {
  border-color: var(--accent);
  outline: none;
}

.presets {
  display: flex;
  gap: 0.35rem;
  flex-wrap: wrap;
}

.presets button {
  background: transparent;
  border: 1px solid var(--line);
  color: var(--text-muted);
  font-size: 0.72rem;
  padding: 0.25rem 0.55rem;
  border-radius: 2px;
  transition: border-color 0.15s ease, color 0.15s ease;
}

.presets button:hover {
  border-color: #2a2a35;
  color: var(--text);
}

.presets button.active {
  border-color: var(--accent);
  color: var(--accent);
}

.hint {
  font-size: 0.68rem;
  color: var(--text-dim);
}

.toggle {
  display: flex;
  align-items: flex-start;
  gap: 0.65rem;
  cursor: pointer;
  padding-top: 0.4rem;
  border-top: 1px solid var(--line);
  margin-top: 0.2rem;
}

.toggle input {
  position: absolute;
  opacity: 0;
  width: 0;
  height: 0;
}

.toggle .box {
  width: 30px;
  height: 17px;
  border-radius: 9px;
  background: var(--line);
  position: relative;
  flex: none;
  margin-top: 0.25rem;
  transition: background 0.18s ease;
}

.toggle .box::after {
  content: '';
  position: absolute;
  top: 2px;
  left: 2px;
  width: 13px;
  height: 13px;
  border-radius: 50%;
  background: var(--text-muted);
  transition: transform 0.18s ease, background 0.18s ease;
}

.toggle input:checked + .box {
  background: var(--accent-dim);
}

.toggle input:checked + .box::after {
  transform: translateX(13px);
  background: var(--accent);
}

.toggle input:focus-visible + .box {
  outline: 1px solid var(--accent);
  outline-offset: 2px;
}

.toggle-text {
  display: flex;
  flex-direction: column;
  gap: 0.15rem;
}

.toggle-text b {
  font-weight: 400;
  font-size: 0.82rem;
  color: var(--text);
}

.toggle-text em {
  font-style: normal;
  font-size: 0.68rem;
  color: var(--text-dim);
}

.actions {
  display: flex;
  gap: 0.6rem;
}

.primary {
  background: var(--accent);
  color: #0b0b0e;
  border: 1px solid var(--accent);
  padding: 0.55rem 1.6rem;
  font-size: 0.8rem;
  letter-spacing: 0.08em;
  border-radius: 2px;
  font-weight: 500;
  transition: filter 0.15s ease;
}

.primary:hover:not(:disabled) {
  filter: brightness(1.08);
}

.primary:disabled {
  opacity: 0.35;
  cursor: not-allowed;
}

.ghost {
  background: transparent;
  border: 1px solid var(--line);
  padding: 0.55rem 1.1rem;
  font-size: 0.8rem;
  color: var(--text-muted);
  border-radius: 2px;
  transition: border-color 0.15s ease, color 0.15s ease;
}

.ghost:hover:not(:disabled) {
  color: var(--text);
  border-color: #2a2a35;
}

.ghost:disabled {
  opacity: 0.3;
  cursor: not-allowed;
}

.progress {
  display: flex;
  flex-direction: column;
  gap: 0.4rem;
}

.bar {
  height: 3px;
  background: var(--line);
  overflow: hidden;
}

.fill {
  height: 100%;
  background: var(--accent);
  transition: width 0.2s ease;
}

.progress-meta {
  display: flex;
  justify-content: space-between;
  font-size: 0.7rem;
  color: var(--text-muted);
}

.result {
  border: 1px solid var(--line);
  background: var(--surface);
  padding: 0.9rem 1.1rem;
  display: flex;
  flex-direction: column;
  gap: 0.5rem;
  align-items: flex-start;
}

.result-title {
  font-size: 0.66rem;
  letter-spacing: 0.2em;
  text-transform: uppercase;
  color: var(--text-dim);
}

.result-path {
  font-size: 0.74rem;
  color: var(--text);
  word-break: break-all;
  user-select: text;
}

.error {
  font-size: 0.74rem;
  color: var(--danger);
  word-break: break-word;
  white-space: pre-wrap;
  user-select: text;
}
</style>
