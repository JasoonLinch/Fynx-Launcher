import type { HTMLAttributes, Ref } from "react";
import { useCursorGlow } from "@/hooks/useCursorGlow";
import { cn } from "@/lib/cn";

type Props = HTMLAttributes<HTMLDivElement> & {
  /** Aktifkan kilau yang mengikuti kursor. */
  interactive?: boolean;
  /** Fill kaca lebih pekat. */
  strong?: boolean;
  ref?: Ref<HTMLDivElement>;
};

export function GlassPanel({ interactive, strong, className, onPointerMove, ...rest }: Props) {
  const glow = useCursorGlow<HTMLDivElement>();
  return (
    <div
      className={cn("glass", strong && "glass-strong", interactive && "glass-interactive", className)}
      onPointerMove={
        interactive
          ? (e) => {
              glow(e);
              onPointerMove?.(e);
            }
          : onPointerMove
      }
      {...rest}
    />
  );
}
