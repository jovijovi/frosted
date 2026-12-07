export type LanguagePref = "auto" | "zh" | "en";
export type EffectiveLanguage = "zh" | "en";
export type LinuxBlurMode = "standalone" | "gnome_extension";
export type FrostTexture =
  | "sandblasted"
  | "coarse_frost"
  | "reeded"
  | "privacy_grid"
  | "diagonal_weave"
  | "smooth"
  | "cathedral"
  | "raindrop"
  | "begonia"
  | "diamond_facet"
  | "ice_crackle"
  | "water_ripple";

export type GnomeExtensionState =
  | "not_installed"
  | "installed_needs_relogin"
  | "installed_disabled"
  | "active"
  | "active_needs_relogin";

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
  texture: FrostTexture;
  always_on_top: boolean;
  language: LanguagePref;
  linux_blur_mode: LinuxBlurMode;
  bounds: WindowBounds;
}

export interface SettingsPatch {
  blur_strength?: number;
  tint_hex?: string;
  opacity?: number;
  texture?: FrostTexture;
  always_on_top?: boolean;
  language?: LanguagePref;
  linux_blur_mode?: LinuxBlurMode;
  fullscreen?: boolean;
}

export interface BackdropInfo {
  has_native_compositor_blur: boolean;
  supports_gnome_extension: boolean;
  gnome_extension_state: GnomeExtensionState;
  gnome_extension_update_available: boolean;
  strategy: string;
}

export interface StateSnapshot {
  settings: AppSettings;
  backdrop: BackdropInfo;
  effective_language: EffectiveLanguage;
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
