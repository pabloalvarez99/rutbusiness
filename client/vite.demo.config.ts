// Demo local (scripts/demo.sh): sirve la web ya armada y reenvía la API, así
// el navegador habla con un solo origen y no hace falta configurar CORS.
import { defineConfig, mergeConfig } from "vite";
import base from "./vite.config";

const api = `http://127.0.0.1:${process.env.DEMO_API_PORT ?? 18080}`;

export default defineConfig((env) =>
  mergeConfig(base(env), {
    preview: {
      host: "127.0.0.1",
      port: Number(process.env.DEMO_PORT ?? 4173),
      strictPort: true,
      proxy: { "/api": api, "/health": api },
    },
  }),
);
