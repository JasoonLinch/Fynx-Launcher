import "@fontsource-variable/inter";
import "@fontsource-variable/jetbrains-mono";
import "@/styles/index.css";
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "@/app/App";
import { Providers } from "@/app/providers";

const root = document.getElementById("root");
if (!root) throw new Error("Elemen #root tidak ditemukan");

// Nonaktifkan menu klik kanan bawaan WebView (diganti context menu kaca di fase berikutnya).
window.addEventListener("contextmenu", (e) => {
  const target = e.target as HTMLElement | null;
  if (!target?.closest("input, textarea")) e.preventDefault();
});

// Mode demo untuk screenshot README (dev saja; tidak ikut build rilis).
const params = new URLSearchParams(window.location.search);
if (import.meta.env.DEV && params.has("demo")) {
  const { setupDemo } = await import("@/dev/demo");
  await setupDemo(params);
}

createRoot(root).render(
  <StrictMode>
    <Providers>
      <App />
    </Providers>
  </StrictMode>,
);
