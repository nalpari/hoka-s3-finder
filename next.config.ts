import type { NextConfig } from "next";

const nextConfig: NextConfig = {
  // Electron 앱이 .next/standalone/server.js를 띄운다(Task 6).
  output: "standalone",
  experimental: {
    agentFeedback: true,
  },
  cacheComponents: true,
  partialPrefetching: true,
  reactCompiler: true,
  turbopack: {
    rules: {
      "*.css": {
        loaders: ["@tailwindcss/turbopack"],
        as: "*.css",
      },
    },
  },
};

export default nextConfig;
