import { TriangleAlert } from "lucide-react";
import { Component, type ErrorInfo, type ReactNode } from "react";
import { GlassButton, GlassPanel } from "@/components/glass";
import { translate } from "@/i18n";
import { useUi } from "@/stores/ui";

type State = { error: Error | null };

/** Error state halaman: satu halaman yang gagal render tidak menjatuhkan seluruh app. */
export class ErrorBoundary extends Component<{ children: ReactNode }, State> {
  state: State = { error: null };

  static getDerivedStateFromError(error: Error): State {
    return { error };
  }

  componentDidCatch(error: Error, info: ErrorInfo) {
    console.error("Halaman gagal dirender", error, info.componentStack);
  }

  render() {
    const { error } = this.state;
    if (!error) return this.props.children;
    const lang = useUi.getState().lang;
    return (
      <GlassPanel className="mt-6 flex flex-col items-center gap-3 px-8 py-14 text-center">
        <TriangleAlert size={28} className="text-warning" aria-hidden />
        <h2 className="text-lg font-semibold text-fg">{translate(lang, "error.pageTitle")}</h2>
        <p className="max-w-[60ch] text-sm text-fg-2">{translate(lang, "error.pageBody")}</p>
        <pre className="max-w-full overflow-x-auto rounded-md bg-black/25 px-3 py-2 text-left font-mono text-xs text-fg-3">
          {error.message}
        </pre>
        <GlassButton variant="primary" onClick={() => this.setState({ error: null })}>
          {translate(lang, "error.retry")}
        </GlassButton>
      </GlassPanel>
    );
  }
}
