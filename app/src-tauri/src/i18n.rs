use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum AppLanguage {
    #[default]
    #[serde(rename = "zh-CN", alias = "zh", alias = "zh-cn")]
    ZhCn,
    #[serde(rename = "en-US", alias = "en", alias = "en-us")]
    EnUs,
}

impl AppLanguage {
    #[allow(dead_code)]
    pub const fn code(self) -> &'static str {
        match self {
            AppLanguage::ZhCn => "zh-CN",
            AppLanguage::EnUs => "en-US",
        }
    }

    pub const fn toggle(self) -> Self {
        match self {
            AppLanguage::ZhCn => AppLanguage::EnUs,
            AppLanguage::EnUs => AppLanguage::ZhCn,
        }
    }

    #[allow(dead_code)]
    pub fn from_code(s: &str) -> Self {
        if s.trim().to_ascii_lowercase().starts_with("en") {
            AppLanguage::EnUs
        } else {
            AppLanguage::ZhCn
        }
    }
}

pub struct NativeStrings {
    pub settings_window_title: &'static str,
    pub tray_init_tooltip: &'static str,
    pub tray_brand: &'static str,
    pub menu_settings: &'static str,
    pub menu_pet_hide: &'static str,
    pub menu_pet_show: &'static str,
    pub menu_pet_lock_on: &'static str,
    pub menu_pet_lock_off: &'static str,
    pub menu_pet_reset: &'static str,
    pub menu_preset_daily: &'static str,
    pub menu_preset_gaming: &'static str,
    pub menu_preset_quiet: &'static str,
    pub menu_pause: &'static str,
    pub menu_resume: &'static str,
    pub menu_reload: &'static str,
    pub menu_autostart_on: &'static str,
    pub menu_autostart_off: &'static str,
    pub menu_language: &'static str,
    pub menu_quit: &'static str,
    pub pet_menu_settings: &'static str,
    pub pet_menu_lock: &'static str,
    pub pet_menu_metrics: &'static str,
    pub pet_menu_size_48: &'static str,
    pub pet_menu_size_64: &'static str,
    pub pet_menu_size_96: &'static str,
    pub pet_menu_hide: &'static str,
    pub err_import_empty: &'static str,
    pub err_import_too_large_prefix: &'static str,
    pub err_import_zip_only: &'static str,
    pub err_import_missing_manifest: &'static str,
    pub err_import_invalid_utf8: &'static str,
    pub err_import_create_dir: &'static str,
    pub err_import_write_stage: &'static str,
    pub err_import_validate: &'static str,
    pub err_import_save: &'static str,
    pub err_no_default_bindings: &'static str,
}

const ZH_CN: NativeStrings = NativeStrings {
    settings_window_title: "PaceSpirit 芯灵 - 设置",
    tray_init_tooltip: "PaceSpirit 芯灵 | 初始化中...",
    tray_brand: "PaceSpirit 芯灵",
    menu_settings: "打开设置面板",
    menu_pet_hide: "隐藏悬浮小灵",
    menu_pet_show: "显示悬浮小灵",
    menu_pet_lock_on: "悬浮小灵穿透：已开启",
    menu_pet_lock_off: "悬浮小灵穿透：未开启",
    menu_pet_reset: "悬浮小灵回到右下角",
    menu_preset_daily: "预设：日常综合",
    menu_preset_gaming: "预设：游戏与 AI",
    menu_preset_quiet: "预设：静音办公",
    menu_pause: "暂停动画",
    menu_resume: "恢复动画",
    menu_reload: "重新扫描角色包",
    menu_autostart_on: "开机自启动：已开启",
    menu_autostart_off: "开机自启动：未开启",
    menu_language: "语言：中文 → English",
    menu_quit: "退出",
    pet_menu_settings: "打开设置面板",
    pet_menu_lock: "锁定位置（鼠标穿透）",
    pet_menu_metrics: "底部显示多指标读数",
    pet_menu_size_48: "尺寸：小 (48px)",
    pet_menu_size_64: "尺寸：中 (64px)",
    pet_menu_size_96: "尺寸：大 (96px)",
    pet_menu_hide: "隐藏悬浮小灵",
    err_import_empty: "导入文件为空",
    err_import_too_large_prefix: "角色包体积超过 20 MiB 上限",
    err_import_zip_only: "仅支持导入 .zip 格式角色包",
    err_import_missing_manifest: "压缩包内缺少 manifest.json",
    err_import_invalid_utf8: "manifest.json 不是有效 UTF-8",
    err_import_create_dir: "创建用户角色包目录失败",
    err_import_write_stage: "写入暂存包失败",
    err_import_validate: "角色包资源校验失败",
    err_import_save: "保存角色包失败",
    err_no_default_bindings: "当前角色包未包含 default_bindings 推荐连线",
};

const EN_US: NativeStrings = NativeStrings {
    settings_window_title: "PaceSpirit - Settings",
    tray_init_tooltip: "PaceSpirit | Initializing...",
    tray_brand: "PaceSpirit",
    menu_settings: "Open Settings",
    menu_pet_hide: "Hide Floating Pet",
    menu_pet_show: "Show Floating Pet",
    menu_pet_lock_on: "Floating Pet Click-Through: ON",
    menu_pet_lock_off: "Floating Pet Click-Through: OFF",
    menu_pet_reset: "Reset Floating Pet Position",
    menu_preset_daily: "Preset: Daily Balanced",
    menu_preset_gaming: "Preset: Gaming & AI",
    menu_preset_quiet: "Preset: Quiet Office",
    menu_pause: "Pause Animation",
    menu_resume: "Resume Animation",
    menu_reload: "Rescan Packs",
    menu_autostart_on: "Launch on Startup: ON",
    menu_autostart_off: "Launch on Startup: OFF",
    menu_language: "Language: English → 中文",
    menu_quit: "Quit",
    pet_menu_settings: "Open Settings",
    pet_menu_lock: "Lock Position (Click-Through)",
    pet_menu_metrics: "Show Bottom Metric Readouts",
    pet_menu_size_48: "Size: Small (48px)",
    pet_menu_size_64: "Size: Medium (64px)",
    pet_menu_size_96: "Size: Large (96px)",
    pet_menu_hide: "Hide Floating Pet",
    err_import_empty: "Imported file is empty",
    err_import_too_large_prefix: "Pack size exceeds the 20 MiB limit",
    err_import_zip_only: "Only .zip pack files are supported",
    err_import_missing_manifest: "Missing manifest.json inside the zip archive",
    err_import_invalid_utf8: "manifest.json is not valid UTF-8",
    err_import_create_dir: "Failed to create user packs directory",
    err_import_write_stage: "Failed to write temporary pack file",
    err_import_validate: "Pack asset validation failed",
    err_import_save: "Failed to save pack file",
    err_no_default_bindings: "Current pack does not include default_bindings",
};

pub const fn strings(lang: AppLanguage) -> &'static NativeStrings {
    match lang {
        AppLanguage::ZhCn => &ZH_CN,
        AppLanguage::EnUs => &EN_US,
    }
}

pub fn localize_status_desc(lang: AppLanguage, raw: &str) -> String {
    match lang {
        AppLanguage::ZhCn => raw.to_string(),
        AppLanguage::EnUs => raw
            .replace("初始化", "Initializing")
            .replace("告警抢占", "Alert")
            .replace("固定状态", "Pinned")
            .replace("仅主指标", "Primary only")
            .replace("并行", "Parallel")
            .replace("轮播", "Rotate")
            .replace("降级->", "fallback->")
            .replace("Bench固定", "Bench fixed")
            .replace("CPU + 电池/内存", "CPU + Battery/RAM")
            .replace("CPU + 内存", "CPU + RAM")
            .replace("GPU + 温度", "GPU + Temp")
            .replace("磁盘 + 网络", "Disk + Net")
            .replace("内存 + 磁盘", "RAM + Disk")
            .replace("网络", "Network"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_language_serde_and_toggle_work() {
        assert_eq!(AppLanguage::default(), AppLanguage::ZhCn);
        assert_eq!(AppLanguage::ZhCn.code(), "zh-CN");
        assert_eq!(AppLanguage::EnUs.code(), "en-US");
        assert_eq!(AppLanguage::ZhCn.toggle(), AppLanguage::EnUs);
        assert_eq!(AppLanguage::EnUs.toggle(), AppLanguage::ZhCn);

        assert_eq!(serde_json::from_str::<AppLanguage>(r#""zh-CN""#).unwrap(), AppLanguage::ZhCn);
        assert_eq!(serde_json::from_str::<AppLanguage>(r#""zh""#).unwrap(), AppLanguage::ZhCn);
        assert_eq!(serde_json::from_str::<AppLanguage>(r#""en-US""#).unwrap(), AppLanguage::EnUs);
        assert_eq!(serde_json::from_str::<AppLanguage>(r#""en""#).unwrap(), AppLanguage::EnUs);
        assert_eq!(serde_json::to_string(&AppLanguage::EnUs).unwrap(), r#""en-US""#);
        assert_eq!(AppLanguage::from_code("en_GB"), AppLanguage::EnUs);
        assert_eq!(AppLanguage::from_code("zh-CN"), AppLanguage::ZhCn);
    }

    #[test]
    fn all_native_strings_are_populated() {
        for lang in [AppLanguage::ZhCn, AppLanguage::EnUs] {
            let s = strings(lang);
            assert!(!s.settings_window_title.is_empty());
            assert!(!s.tray_init_tooltip.is_empty());
            assert!(!s.menu_language.is_empty());
            assert!(!s.pet_menu_settings.is_empty());
            assert!(!s.err_import_empty.is_empty());
        }
    }

    #[test]
    fn localize_status_desc_translates_resolver_tokens() {
        assert_eq!(
            localize_status_desc(AppLanguage::EnUs, "并行 (gpu.usage(降级->cpu.usage) 75% + builtin:mem_bar)"),
            "Parallel (gpu.usage(fallback->cpu.usage) 75% + builtin:mem_bar)"
        );
        assert_eq!(
            localize_status_desc(AppLanguage::EnUs, "轮播[1/3] CPU + 电池/内存: cpu.usage 20%"),
            "Rotate[1/3] CPU + Battery/RAM: cpu.usage 20%"
        );
        assert_eq!(
            localize_status_desc(AppLanguage::ZhCn, "初始化"),
            "初始化"
        );
    }
}
