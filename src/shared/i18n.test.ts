import { describe, expect, it } from "vitest";
import { MESSAGES, resolveUiLanguage, t } from "./i18n";

describe("i18n", () => {
  it("resolves explicit and automatic locale preferences", () => {
    expect(resolveUiLanguage("zh", "en-US")).toBe("zh");
    expect(resolveUiLanguage("en", "zh-CN")).toBe("en");
    expect(resolveUiLanguage("auto", "zh-CN")).toBe("zh");
    expect(resolveUiLanguage("auto", "zh_TW.UTF-8")).toBe("zh");
    expect(resolveUiLanguage("auto", "en-US")).toBe("en");
  });

  it("keeps zh and en dictionaries completely aligned with non-empty values", () => {
    const enKeys = Object.keys(MESSAGES.en).sort();
    const zhKeys = Object.keys(MESSAGES.zh).sort();
    expect(zhKeys).toEqual(enKeys);

    for (const key of enKeys as Array<keyof typeof MESSAGES.en>) {
      expect(t("en", key).trim().length).toBeGreaterThan(0);
      expect(t("zh", key).trim().length).toBeGreaterThan(0);
    }
  });
});
