import { useId, type InputHTMLAttributes, type ReactNode, type Ref } from "react";
import { cn } from "@/lib/cn";

type Props = Omit<InputHTMLAttributes<HTMLInputElement>, "size"> & {
  ref?: Ref<HTMLInputElement>;
  label: string;
  /** Label hanya untuk screen reader (mis. kolom pencarian dengan ikon). */
  hideLabel?: boolean;
  icon?: ReactNode;
  hint?: string;
  error?: string;
};

export function GlassInput({ label, hideLabel, icon, hint, error, className, id, ...rest }: Props) {
  const autoId = useId();
  const inputId = id ?? autoId;
  const hintId = `${inputId}-hint`;
  return (
    <div className={cn("flex flex-col gap-1.5", className)}>
      <label htmlFor={inputId} className={cn("text-[13px] font-medium text-fg-2", hideLabel && "sr-only")}>
        {label}
      </label>
      <div
        className={cn(
          "glass flex h-10 items-center gap-2 rounded-md px-3",
          "focus-within:outline-2 focus-within:outline-offset-2 focus-within:outline-accent",
          error && "border-danger",
        )}
      >
        {icon && (
          <span aria-hidden className="text-fg-3">
            {icon}
          </span>
        )}
        <input
          id={inputId}
          aria-invalid={error ? true : undefined}
          aria-describedby={hint || error ? hintId : undefined}
          className="h-full min-w-0 flex-1 bg-transparent text-sm text-fg outline-none placeholder:text-fg-3"
          {...rest}
        />
      </div>
      {(hint || error) && (
        <p id={hintId} className={cn("text-xs", error ? "text-danger" : "text-fg-3")}>
          {error ?? hint}
        </p>
      )}
    </div>
  );
}
