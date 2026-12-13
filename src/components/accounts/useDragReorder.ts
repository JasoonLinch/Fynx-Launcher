import { useRef, useState, type DragEvent } from "react";
import { errorMessage } from "@/lib/tauri";
import { useAccounts } from "@/stores/accounts";
import { toast } from "@/stores/toast";

/**
 * Drag & drop urutan akun dengan HTML5 DnD (bekerja untuk grid maupun list).
 * Urutan pratinjau berubah saat kursor melewati item lain; disimpan saat drag selesai.
 * Catatan: butuh `dragDropEnabled: false` di tauri.conf.json agar event DnD sampai ke WebView di Windows.
 */
export function useDragReorder(ids: string[], errorTitle: string) {
  const [order, setOrder] = useState<string[] | null>(null);
  const [draggingId, setDraggingId] = useState<string | null>(null);
  const original = useRef<string[]>([]);

  const onDragStart = (id: string, e: DragEvent) => {
    original.current = ids;
    setOrder(ids);
    setDraggingId(id);
    e.dataTransfer.effectAllowed = "move";
    e.dataTransfer.setData("text/plain", id);
  };

  const onDragOver = (overId: string, e: DragEvent) => {
    if (!draggingId) return;
    e.preventDefault();
    e.dataTransfer.dropEffect = "move";
    if (overId === draggingId) return;
    setOrder((cur) => {
      const list = [...(cur ?? ids)];
      const from = list.indexOf(draggingId);
      const to = list.indexOf(overId);
      if (from < 0 || to < 0) return cur;
      list.splice(from, 1);
      list.splice(to, 0, draggingId);
      return list;
    });
  };

  const onDragEnd = () => {
    const final = order;
    setDraggingId(null);
    setOrder(null);
    if (!final || final.join() === original.current.join()) return;
    useAccounts
      .getState()
      .reorder(final)
      .catch((err: unknown) => toast.error(errorTitle, errorMessage(err)));
  };

  return { order, draggingId, onDragStart, onDragOver, onDragEnd };
}
