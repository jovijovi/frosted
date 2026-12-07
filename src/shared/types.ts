export type LanguagePref = "auto" | "zh" | "en";
export type EffectiveLanguage = "zh" | "en";
export type LinuxFallbackMode = "auto_capture" | "manual_capture" | "frost_only";

export interface WindowBounds {
  x: number | null;
  y: number | null;
  width: number;
  height: number;
  fullscreen: boolean;
}

export interface AppSettings {
  blur_strength: number;
  tint_hex: string;
  opacity: number;
  always_on_top: boolean;
  language: LanguagePref;
  linux_fallback_mode: LinuxFallbackMode;
  bounds: WindowBounds;
}

export interface SettingsPatch {
  blur_strength?: number;
  tint_hex?: string;
  opacity?: number;
  always_on_top?: boolean;
  language?: LanguagePref;
  linux_fallback_mode?: LinuxFallbackMode;
  fullscreen?: boolean;
}

export interface BackdropInfo {
  supports_capture_fallback: boolean;
  prefers_capture_fallback: boolean;
}

export interface StateSnapshot {
  settings: AppSettings;
  backdrop: BackdropInfo;
  effective_language: EffectiveLanguage;
}

export interface BackdropPayload {
  data_url: string | null;
}

export type ResizeDirection =
  | "North"
  | "South"
  | "East"
  | "West"
  | "NorthEast"
  | "NorthWest"
  | "SouthEast"
  | "SouthWest";
