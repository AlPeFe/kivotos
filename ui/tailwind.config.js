/** @type {import('tailwindcss').Config} */
export default {
  content: ["./index.html", "./src/**/*.{svelte,ts}"],
  theme: {
    extend: {
      colors: {
        kv: {
          bg: "#0f1115",
          panel: "#171a21",
          card: "#1f2430",
          accent: "#7c5cff",
          accent2: "#22d3ee",
          text: "#e7e9ee",
          muted: "#8a93a3",
        },
      },
      fontFamily: {
        sans: ["SF Pro Text", "SF Pro Display", "Avenir Next", "Helvetica Neue", "Segoe UI", "sans-serif"],
      },
    },
  },
  plugins: [],
};
