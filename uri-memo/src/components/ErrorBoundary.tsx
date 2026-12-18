import { Component, type ErrorInfo, type ReactNode } from "react";
import { t } from "../i18n";

/**
 * Last line of defense for rendering errors: without it React unmounts everything and leaves a
 * blank window. The error goes to the app log (console.error is forwarded by platform/logging).
 * Notes are saved as they are typed, so reloading loses nothing.
 */
export class ErrorBoundary extends Component<{ children: ReactNode }, { failed: boolean }> {
  state = { failed: false };

  static getDerivedStateFromError() {
    return { failed: true };
  }

  componentDidCatch(error: Error, info: ErrorInfo) {
    console.error("render error", error, info.componentStack);
  }

  render() {
    if (!this.state.failed) return this.props.children;
    return (
      <div className="crash-screen" role="alert">
        <p>{t("문제가 생겨 화면을 표시하지 못했습니다.")}</p>
        <p className="dialog-hint">{t("메모는 저장되어 있습니다. 다시 불러오면 이어서 쓸 수 있습니다.")}</p>
        <button type="button" className="text-btn primary" onClick={() => window.location.reload()}>
          {t("다시 불러오기")}
        </button>
      </div>
    );
  }
}
