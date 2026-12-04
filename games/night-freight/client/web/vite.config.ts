import { defineConfig, type Plugin } from "vite";
import react from "@vitejs/plugin-react";

/**
 * Development server only: makes the browser revalidate the pre-bundled dependencies on every load.
 *
 * Vite serves them as `immutable` for a year. Babylon loads its shader modules lazily through plain
 * `import("./default.fragment-HASH.js")` URLs, so a browser keeps a copy of those files even after
 * Vite has re-bundled the dependencies under new chunk names. The cached copy then imports chunks
 * that no longer exist ("504 Outdated Optimize Dep"), Babylon cannot compile its shaders, and the 3D
 * scene stays empty (only particles are drawn) until the browser cache is cleared; a hard reload
 * does not reach dynamically imported modules. With `no-cache` the browser asks first and gets a
 * cheap 304 when nothing changed.
 */
function revalidateOptimizedDeps(): Plugin {
  return {
    name: "revalidate-optimized-deps",
    apply: "serve",
    configureServer(server) {
      // The project has no Node typings, so the connect request and response are typed loosely here.
      // eslint-disable-next-line @typescript-eslint/no-explicit-any
      server.middlewares.use((req: any, res: any, next: () => void) => {
        if (req.url?.includes("/node_modules/.vite/deps/")) {
          const setHeader = res.setHeader.bind(res);
          res.setHeader = (name: string, value: unknown) => setHeader(name, name.toLowerCase() === "cache-control" ? "no-cache" : value);
        }
        next();
      });
    }
  };
}

export default defineConfig({
  base: "./",
  plugins: [react(), revalidateOptimizedDeps()],
  resolve: { dedupe: ["react", "react-dom"] }
});
