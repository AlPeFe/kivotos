/** @type {import('tailwindcss').Config} */
export default {
  content: ["./index.html", "./src/**/*.{svelte,ts}"],
  theme: {
    extend: {
      fontFamily: {
        pixel: ["ArkPixel", "OpenMono", "ui-monospace", "monospace"],
        serif: ["ArkPixel", "OpenMono", "ui-monospace", "monospace"],
        sans: ["OpenMono", "ui-monospace", "SFMono-Regular", "Menlo", "monospace"],
        mono: ["OpenMono", "ui-monospace", "SFMono-Regular", "Menlo", "monospace"],
        "mono-cond": ["OpenMono Condensed", "OpenMono", "ui-monospace", "monospace"],
        "mono-xcond": ["OpenMono ExtraCondensed", "OpenMono", "ui-monospace", "monospace"],
      },
    },
  },
  plugins: [],
};
