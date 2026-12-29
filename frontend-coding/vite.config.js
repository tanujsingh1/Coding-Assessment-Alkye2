import { loadEnv } from "vite";
export default ({ mode }) => ({
  server: {
    proxy: {
      "/api": {
        target:
          loadEnv(mode, ".", "API_").API_TARGET || "http://127.0.0.1:8080",
        rewrite: (path) => path.slice(4),
      },
    },
  },
});
