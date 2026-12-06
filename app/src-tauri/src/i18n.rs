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

    #[allow(dead_code)]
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
    pub menu_pause: &'static str,
    pub menu_resume: &'static str,
    pub menu_quit: &'static str,
    pub menu_unavailable_fmt: &'static str,
    pub tooltip_unavailable: &'static str,
    pub notify_title: &'static str,
    pub notify_body_fmt: &'static str,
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
    /// Windows lite build only: shown at startup when .NET 10 is not installed.
    #[allow(dead_code)]
    pub runtime_missing_message: &'static str,
}

const ZH_CN: NativeStrings = NativeStrings {
    settings_window_title: "PulseSprite - 设置",
    tray_init_tooltip: "PulseSprite | 初始化中...",
    tray_brand: "PulseSprite",
    menu_settings: "打开设置",
    menu_pet_hide: "隐藏悬浮窗",
    menu_pet_show: "显示悬浮窗",
    menu_pet_lock_on: "悬浮窗穿透：已开启",
    menu_pet_lock_off: "悬浮窗穿透：未开启",
    menu_pause: "暂停动画",
    menu_resume: "恢复动画",
    menu_quit: "退出",
    menu_unavailable_fmt: "⚠ {n} 个指标读不到，点击修改",
    tooltip_unavailable: "读不到",
    notify_title: "PulseSprite",
    notify_body_fmt: "{names}读不到，{n} 个效果受影响（可在托盘菜单打开设置修改）",
    pet_menu_settings: "打开设置",
    pet_menu_lock: "锁定位置（鼠标穿透）",
    pet_menu_metrics: "底部显示多指标读数",
    pet_menu_size_48: "尺寸：小 (48px)",
    pet_menu_size_64: "尺寸：中 (64px)",
    pet_menu_size_96: "尺寸：大 (96px)",
    pet_menu_hide: "隐藏悬浮窗",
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
    runtime_missing_message: "风扇与温度传感器需要 .NET 10 Runtime（未检测到；.NET 8/9 不满足）。\r\n\r\n下载地址：\r\nhttps://dotnet.microsoft.com/download/dotnet/10.0\r\n（请选择 Windows x64 → .NET Runtime 10.0.x）\r\n\r\n是否现在用浏览器打开下载页面？安装完成后请重新启动 PulseSprite。",
};

const EN_US: NativeStrings = NativeStrings {
    settings_window_title: "PulseSprite - Settings",
    tray_init_tooltip: "PulseSprite | Initializing...",
    tray_brand: "PulseSprite",
    menu_settings: "Open Settings",
    menu_pet_hide: "Hide Floating Window",
    menu_pet_show: "Show Floating Window",
    menu_pet_lock_on: "Floating Click-Through: ON",
    menu_pet_lock_off: "Floating Click-Through: OFF",
    menu_pause: "Pause Animation",
    menu_resume: "Resume Animation",
    menu_quit: "Quit",
    menu_unavailable_fmt: "⚠ {n} metric(s) unreadable - click to fix",
    tooltip_unavailable: "Unavailable",
    notify_title: "PulseSprite",
    notify_body_fmt: "{names} cannot be read; {n} effect(s) affected (open Settings from the tray menu to change)",
    pet_menu_settings: "Open Settings",
    pet_menu_lock: "Lock Position (Click-Through)",
    pet_menu_metrics: "Show Bottom Metric Readouts",
    pet_menu_size_48: "Size: Small (48px)",
    pet_menu_size_64: "Size: Medium (64px)",
    pet_menu_size_96: "Size: Large (96px)",
    pet_menu_hide: "Hide Floating Window",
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
    runtime_missing_message: "Fan and temperature sensors require .NET 10 Runtime (not detected; .NET 8/9 is not enough).\r\n\r\nDownload:\r\nhttps://dotnet.microsoft.com/download/dotnet/10.0\r\n(Choose Windows x64 -> .NET Runtime 10.0.x)\r\n\r\nOpen the download page in your browser now? Restart PulseSprite after installing.",
};

/// Human-readable name for a metric key in notifications / tooltips.
pub fn metric_label(lang: AppLanguage, key: &str) -> String {
    let zh = matches!(lang, AppLanguage::ZhCn);
    let name = match (key, zh) {
        ("cpu.usage", true) => "CPU 占用",
        ("cpu.usage", false) => "CPU usage",
        ("gpu.usage", true) => "GPU 占用",
        ("gpu.usage", false) => "GPU usage",
        ("mem.usage", true) => "内存占用",
        ("mem.usage", false) => "Memory usage",
        ("disk.usage", true) => "磁盘占用",
        ("disk.usage", false) => "Disk usage",
        ("net.speed", true) => "网速",
        ("net.speed", false) => "Network speed",
        ("temp.cpu", true) => "CPU 温度",
        ("temp.cpu", false) => "CPU temperature",
        ("temp.gpu", true) => "GPU 温度",
        ("temp.gpu", false) => "GPU temperature",
        ("fan.cpu", true) => "风扇转速",
        ("fan.cpu", false) => "Fan speed",
        ("fan.sys", true) => "机箱风扇转速",
        ("fan.sys", false) => "System fan speed",
        ("battery.level", true) => "电池电量",
        ("battery.level", false) => "Battery level",
        _ => return key.to_string(),
    };
    name.to_string()
}

/// "风扇转速读不到，3 个效果受影响" style summary.
pub fn notify_body(lang: AppLanguage, metrics: &[String], effects: usize) -> String {
    let sep = if matches!(lang, AppLanguage::ZhCn) { "、" } else { ", " };
    let names = metrics
        .iter()
        .map(|m| metric_label(lang, m))
        .collect::<Vec<_>>()
        .join(sep);
    strings(lang)
        .notify_body_fmt
        .replace("{names}", &names)
        .replace("{n}", &effects.to_string())
}

pub fn menu_unavailable_text(lang: AppLanguage, count: usize) -> String {
    strings(lang).menu_unavailable_fmt.replace("{n}", &count.to_string())
}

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
            .replace("固定预览", "Pinned")
            .replace("固定状态", "Pinned")
            .replace("水位 ", "Fill ")
            .replace("无填充", "No fill")
            .replace("告警抢占", "Alert")
            .replace("仅主指标", "Primary only")
            .replace("并行", "Parallel")
            .replace("轮播", "Rotate")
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
            assert!(!s.menu_settings.is_empty());
            assert!(!s.menu_quit.is_empty());
            assert!(!s.pet_menu_settings.is_empty());
            assert!(!s.err_import_empty.is_empty());
            assert!(!s.runtime_missing_message.is_empty());
        }
    }

    #[test]
    fn unavailable_texts_are_localized() {
        assert_eq!(
            menu_unavailable_text(AppLanguage::ZhCn, 2),
            "⚠ 2 个指标读不到，点击修改"
        );
        assert!(menu_unavailable_text(AppLanguage::EnUs, 2).contains("2 metric"));
        assert!(notify_body(AppLanguage::ZhCn, &["fan.cpu".into()], 3).starts_with("风扇转速读不到"));
        assert!(notify_body(AppLanguage::EnUs, &["fan.cpu".into()], 3).starts_with("Fan speed cannot"));
    }

    #[test]
    fn localize_status_desc_translates_resolver_tokens() {
        assert_eq!(
            localize_status_desc(AppLanguage::EnUs, "并行 (gpu.usage 75% + builtin:mem_bar)"),
            "Parallel (gpu.usage 75% + builtin:mem_bar)"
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
