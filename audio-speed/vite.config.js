import { defineConfig } from 'vite'
import vue from '@vitejs/plugin-vue'

// Tauri 需要固定端口；src-tauri 不参与前端热更新监听
export default defineConfig({
  plugins: [vue()],
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    watch: { ignored: ['**/src-tauri/**'] }
  }
})
