import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
import path from "node:path";

export default defineConfig({
  plugins: [react()],
  resolve: {
    alias: {
      "@": path.resolve(__dirname, "./frontend/src"),
    },
  },
  server: {
    proxy: {
      "/api": "http://127.0.0.1:8000",
      "/u": "http://127.0.0.1:8000",
      "/health": "http://127.0.0.1:8000",
      "/up": "http://127.0.0.1:8000",
    },
  },
  build: {
    rollupOptions: {
      output: {
        manualChunks: {
          // Isola o three.js (usado só pela tela de carregamento) num chunk
          // próprio e cacheável, fora do bundle de entrada.
          three: ["three"],
        },
      },
    },
  },
});
