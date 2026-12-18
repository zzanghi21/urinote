import { getVersion } from "@tauri-apps/api/app";
import { useEffect, useState } from "react";
import { useT } from "../../i18n";
import { inTauri } from "../../platform/env";

/**
 * App version and the open-source license notice. The notice must ship with the app on every
 * platform (the Windows installer also copies it next to the app; Android has no other copy).
 */
export function AboutSection() {
  const t = useT();
  const [version, setVersion] = useState<string | null>(null);
  const [licenses, setLicenses] = useState<string | null>(null);
  const [open, setOpen] = useState(false);

  useEffect(() => {
    if (inTauri) void getVersion().then(setVersion);
  }, []);

  const toggle = async () => {
    if (!open && licenses === null) {
      // separate chunk (about 1 MB): loaded only when asked for
      const text = (await import("../../../../THIRD_PARTY_LICENSES.md?raw")).default;
      setLicenses(text);
    }
    setOpen((o) => !o);
  };

  return (
    <>
      <h3 className="dialog-section">{t("정보")}</h3>
      <p className="dialog-hint">
        Urinote {version ?? ""} · MIT License
      </p>
      <button type="button" className="link-btn" onClick={() => void toggle()} aria-expanded={open}>
        {open ? t("오픈소스 라이선스 닫기") : t("오픈소스 라이선스")}
      </button>
      {open && licenses !== null && <pre className="license-text">{licenses}</pre>}
    </>
  );
}
