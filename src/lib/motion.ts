import type { Transition, Variants } from "motion/react";

/** Spring standar seluruh aplikasi (spec §12.5). */
export const spring: Transition = { type: "spring", stiffness: 380, damping: 30 };

/** Ganti halaman: crossfade + blur. Keluar lebih cepat dari masuk. */
export const pageVariants: Variants = {
  initial: { opacity: 0, y: 6, filter: "blur(8px)" },
  enter: {
    opacity: 1,
    y: 0,
    filter: "blur(0px)",
    transition: { duration: 0.24, ease: [0.22, 1, 0.36, 1] },
  },
  exit: { opacity: 0, filter: "blur(6px)", transition: { duration: 0.14, ease: "easeIn" } },
};

/** Kontainer dengan stagger 30 ms untuk kartu. */
export const staggerContainer: Variants = {
  hidden: {},
  show: { transition: { staggerChildren: 0.03 } },
};

/** Kartu muncul: fade + translateY 8px. */
export const fadeUp: Variants = {
  hidden: { opacity: 0, y: 8 },
  show: { opacity: 1, y: 0, transition: spring },
};
