import { useConfirm } from "@/stores/confirm";
import { GlassButton } from "./GlassButton";
import { GlassModal } from "./GlassModal";

/** Render dialog konfirmasi global (dipicu lewat `confirm()` dari stores/confirm). */
export function ConfirmHost() {
  const current = useConfirm((s) => s.current);
  const settle = useConfirm((s) => s.settle);
  return (
    <GlassModal
      open={current !== null}
      alert
      size="sm"
      onClose={() => settle(false)}
      title={current?.title ?? ""}
      description={current?.body}
      footer={
        <>
          <GlassButton variant="ghost" onClick={() => settle(false)}>
            {current?.cancelLabel ?? "Batal"}
          </GlassButton>
          <GlassButton
            data-autofocus
            variant={current?.danger ? "danger" : "primary"}
            onClick={() => settle(true)}
          >
            {current?.confirmLabel}
          </GlassButton>
        </>
      }
    >
      {null}
    </GlassModal>
  );
}
