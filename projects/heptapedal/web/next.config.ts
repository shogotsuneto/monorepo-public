import path from "node:path";
import type { NextConfig } from "next";

// The repository's root (or its copy in Bazel's output tree): the npm packages are stored there,
// once for the whole workspace, and this package's node_modules/ links into that store. Turbopack
// compiles nothing outside its root, so the root is set there rather than here
// (specs/017-heptapedal-nextjs-scaffold/research.md, R3).
const workspaceRoot = path.resolve(import.meta.dirname, "../../..");

const nextConfig: NextConfig = {
  reactStrictMode: true,
  // The build also writes .next/standalone/: a server.js and only the npm files it uses, which the
  // image holds (specs/021-heptapedal-web-deploy/research.md, R1). The browser tests still run the
  // build as before.
  output: "standalone",
  turbopack: { root: workspaceRoot },
  outputFileTracingRoot: workspaceRoot,
  // Next writes an AGENTS.md for coding agents into the package; the repository's own AGENTS.md
  // holds the rules for agents.
  agentRules: false,
  experimental: { agentUpgrade: false },
};

export default nextConfig;
