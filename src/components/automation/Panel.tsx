import { motion } from "motion/react";
import type { ReactNode } from "react";
import { GlassPanel } from "@/components/glass";
import { fadeUp } from "@/lib/motion";

/** Kartu bagian halaman Automation: judul, deskripsi, aksi kanan, isi. */
export function Panel(props: { id?: string; title: string; body?: string; aside?: ReactNode; children?: ReactNode }) {
  return (
    <motion.div variants={fadeUp} id={props.id}>
      <GlassPanel className="p-6">
        <div className="flex flex-wrap items-start justify-between gap-3">
          <div className="min-w-0">
            <h2 className="text-base font-semibold text-fg">{props.title}</h2>
            {props.body && <p className="mt-1 max-w-2xl text-sm text-fg-2">{props.body}</p>}
          </div>
          {props.aside}
        </div>
        {props.children && <div className="mt-5">{props.children}</div>}
      </GlassPanel>
    </motion.div>
  );
}
