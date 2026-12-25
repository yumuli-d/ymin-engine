use super::*;
#[derive(Serialize, Deserialize)]
struct Config {
    schema_version: u32,
    engine: System,
    appearance: Appearance,
    dock: Dock,
    widgets: Vec<widgets::Clock>,
}
#[derive(Serialize, Deserialize)]
struct System {
    hide_icons_on_start: bool,
    startup: bool,
}
#[derive(Serialize, Deserialize)]
struct Appearance {
    #[serde(alias = "style")]
    dock: theme::Style,
    custom: Vec<theme::Style>,
    #[serde(default)]
    ui: Option<theme::Mode>,
    #[serde(default)]
    menu: MenuTheme,
    #[serde(default)]
    widget: usize,
    #[serde(default)]
    hover: HoverConfig,
    #[serde(default)]
    tooltip: TooltipConfig,
}
#[derive(Serialize, Deserialize, Default)]
enum MenuTheme {
    #[default]
    System,
}
#[derive(Serialize, Deserialize)]
struct Dock {
    items: Vec<DockItem>,
    position: Option<[f32; 2]>,
    locked: bool,
    enabled: bool,
    hidden: bool,
    #[serde(default)]
    placement: Option<DockPlacement>,
}
pub(super) fn load(dir: &Path) -> std::io::Result<(Vec<DockItem>, Preferences)> {
    let file = dir.join("engine.json");
    if file.exists() {
        let mut cfg: Config = serde_json::from_slice(&fs::read(file)?)?;
        if cfg
            .dock
            .position
            .is_some_and(|p| p.iter().any(|v| !v.is_finite() || v.abs() > 100000.))
        {
            cfg.dock.position = None;
        }
        if cfg.schema_version != 1 {
            return Err(std::io::Error::other("不支持的配置版本"));
        }
        if let Some(mode) = cfg.appearance.ui {
            cfg.appearance.dock.mode = mode;
        }
        theme::validate(&mut cfg.appearance.dock);
        for style in &mut cfg.appearance.custom {
            theme::validate(style)
        }
        cfg.appearance.hover.validate();
        cfg.appearance.tooltip.validate();
        if let Some(placement) = &mut cfg.dock.placement {
            placement.validate();
        }
        CUSTOMS.replace(cfg.appearance.custom);
        DOCK_STATE.set((cfg.dock.enabled, cfg.dock.hidden));
        widgets::load(cfg.widgets, cfg.appearance.widget);
        return Ok((
            cfg.dock.items,
            Preferences {
                schema_version: 2,
                locked: cfg.dock.locked,
                position: cfg.dock.position,
                hide_icons_on_start: cfg.engine.hide_icons_on_start,
                style: cfg.appearance.dock,
                hover: cfg.appearance.hover,
                tooltip: cfg.appearance.tooltip,
                placement: cfg.dock.placement,
            },
        ));
    }
    DOCK_STATE.set((true, false));
    let items = read_legacy::<Vec<DockItem>>(dir, "apps.json")?.unwrap_or_else(default_items);
    let mut styles = read_legacy::<Vec<theme::Style>>(dir, "themes.json")?.unwrap_or_default();
    for style in &mut styles {
        theme::validate(style)
    }
    CUSTOMS.replace(styles);
    let preferences = load_preferences(dir);

    if preferences.schema_version != 2 {
        return Err(std::io::Error::other("旧配置无法读取"));
    }
    write(dir, &items, &preferences)?;
    Ok((items, preferences))
}
fn read_legacy<T: serde::de::DeserializeOwned>(
    dir: &Path,
    name: &str,
) -> std::io::Result<Option<T>> {
    match fs::read(dir.join(name)) {
        Ok(bytes) => Ok(Some(serde_json::from_slice(&bytes)?)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}
pub(super) fn save(state: &AppState) -> std::io::Result<()> {
    commit(state, &state.preferences)
}
pub(super) fn commit(state: &AppState, p: &Preferences) -> std::io::Result<()> {
    write(&state.config_dir, &state.items, p)
}
fn write(dir: &Path, items: &[DockItem], p: &Preferences) -> std::io::Result<()> {
    let widgets = widgets::snapshot();
    let (enabled, hidden) = DOCK_STATE.get();
    let cfg = Config {
        schema_version: 1,
        engine: System {
            hide_icons_on_start: p.hide_icons_on_start,
            startup: unsafe { startup_enabled().unwrap_or(false) },
        },
        appearance: Appearance {
            dock: p.style,
            ui: Some(p.style.mode),
            menu: MenuTheme::System,
            widget: widgets::default_theme(),
            custom: CUSTOMS.with_borrow(Clone::clone),
            hover: p.hover.clone(),
            tooltip: p.tooltip.clone(),
        },
        dock: Dock {
            items: items.to_vec(),
            position: p.position,
            locked: p.locked,
            enabled,
            hidden,
            placement: p.placement.clone(),
        },
        widgets,
    };
    write_json(dir, "engine.json", &cfg)
}
