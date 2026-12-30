// Next's recommended rules with its TypeScript rules (specs/017-heptapedal-nextjs-scaffold/research.md,
// R5). Run through Bazel: bazel build --config=lint //...
import nextCoreWebVitals from "eslint-config-next/core-web-vitals";
import nextTypescript from "eslint-config-next/typescript";

const config = [
  ...nextCoreWebVitals,
  ...nextTypescript,
  {
    rules: {
      // Checks links into pages/ (the Pages Router); this app has only app/ (the App Router).
      "@next/next/no-html-link-for-pages": "off",
    },
  },
  { ignores: [".next/**", "next-env.d.ts"] },
];

export default config;
