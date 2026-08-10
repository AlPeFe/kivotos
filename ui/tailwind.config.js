/** @type {import('tailwindcss').Config} */
export default {
  content: ["./index.html", "./src/**/*.{svelte,ts}"],
  theme: {
    extend: {
      colors: {
        kv: {
          bg: "#0b0b10",
          panel: "#14141c",
          card: "#1a1a24",
          accent: "#7c3aed",
          accent2: "#22d3ee",
          text: "#e4e4e7",
          muted: "#9a9aa5",
        },
      },
      fontFamily: {
        sans: ["Inter", "system-ui", "sans-serif"],
        mono: ["JetBrains Mono", "Consolas", "monospace"],
        pixel: ["VT323", "Courier New", "monospace"],
      },
    },
  },
  plugins: [],
};
