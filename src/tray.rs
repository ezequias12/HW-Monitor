//! Notification area icon and menu. Hover events drive the popup; the native
//! tooltip is not used because it is limited to 127 characters.
use crate::{desktop, icon, settings::Level};
use std::error::Error;
use tray_icon::{
    Icon, MouseButton, MouseButtonState, Rect, TrayIcon, TrayIconBuilder, TrayIconEvent,
    menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu},
};
use windows_sys::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSMICON};
use winreg::{RegKey, enums::HKEY_CURRENT_USER};

#[derive(Clone, Copy, PartialEq)]
struct Look {
    light_taskbar: bool,
    paused: bool,
    level: Level,
    size: i32,
}

impl Look {
    fn current(level: Level, paused: bool) -> Self {
        let light = RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize")
            .and_then(|k| k.get_value::<u32, _>("SystemUsesLightTheme"));
        Self {
            light_taskbar: light.is_ok_and(|v| v != 0),
            paused,
            level,
            // SAFETY: no pointers involved.
            size: unsafe { GetSystemMetrics(SM_CXSMICON) }.clamp(16, 64),
        }
    }

    fn ink(self) -> icon::Rgba {
        match (self.paused, self.level, self.light_taskbar) {
            (true, ..) => [128, 128, 128, 255],
            (_, Level::Critical, false) => [255, 99, 105, 255],
            (_, Level::Critical, true) => [200, 30, 40, 255],
            (_, Level::High, false) => [245, 165, 36, 255],
            (_, Level::High, true) => [160, 90, 0, 255],
            (_, _, false) => icon::LIGHT,
            (_, _, true) => icon::DARK,
        }
    }

    fn icon(self) -> Result<Icon, Box<dyn Error>> {
        let size = self.size as u32;
        Ok(Icon::from_rgba(
            icon::render(&icon::glyph(self.ink()), size),
            size,
            size,
        )?)
    }
}

/// What the Widgets submenu shows.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WidgetMenu {
    pub skins: Vec<SkinItem>,
    /// Names of the saved layouts.
    pub layouts: Vec<String>,
    /// The one in use, or empty.
    pub layout: String,
    /// There is something to edit.
    pub any: bool,
    pub editing: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SkinItem {
    /// Folder under `skins`, such as "vercel/red", "fluent/red" or "local/red".
    pub folder: String,
    /// Pack title for grouping in submenus, or empty for top-level skins.
    pub pack: String,
    /// Text of the entry.
    pub name: String,
    /// There is at least one widget open with this skin.
    pub open: bool,
}

/// Id, text (with `&` doubled) and checked state of each skin entry.
fn entries(skins: &[SkinItem]) -> Vec<(String, String, bool)> {
    skins
        .iter()
        .map(|skin| {
            (
                format!("widget:{}", skin.folder),
                skin.name.replace('&', "&&"),
                skin.open,
            )
        })
        .collect()
}

/// Groups skins by pack label while preserving their order.
fn groups(skins: &[SkinItem]) -> Vec<(&str, Vec<&SkinItem>)> {
    let mut list: Vec<(&str, Vec<&SkinItem>)> = Vec::new();
    for skin in skins {
        if let Some((_, items)) = list.iter_mut().find(|(pack, _)| *pack == skin.pack) {
            items.push(skin);
        } else {
            list.push((skin.pack.as_str(), vec![skin]));
        }
    }
    list
}

/// Replaces the children of the Widgets submenu. The placeholder has no id
/// because it is disabled and never fires an event.
fn fill(submenu: &Submenu, menu: &WidgetMenu) -> tray_icon::menu::Result<()> {
    while submenu.remove_at(0).is_some() {}
    if menu.skins.is_empty() {
        submenu.append(&MenuItem::new("No hay skins instaladas", false, None))?;
    } else {
        let grouped = groups(&menu.skins);
        let use_submenus = grouped.len() > 1 || grouped.iter().any(|(pack, _)| !pack.is_empty());
        if use_submenus {
            for (pack, items) in grouped {
                let title = if pack.is_empty() {
                    "Personalizadas".to_owned()
                } else {
                    pack.replace('&', "&&")
                };
                let pack_menu = Submenu::new(title, true);
                let owned: Vec<_> = items.into_iter().cloned().collect();
                for (id, text, checked) in entries(&owned) {
                    pack_menu.append(&CheckMenuItem::with_id(id, text, true, checked, None))?;
                }
                submenu.append(&pack_menu)?;
            }
        } else {
            for (id, text, checked) in entries(&menu.skins) {
                submenu.append(&CheckMenuItem::with_id(id, text, true, checked, None))?;
            }
        }
    }
    submenu.append(&PredefinedMenuItem::separator())?;
    if !menu.layouts.is_empty() {
        let layouts = Submenu::new("Disposiciones", true);
        for name in &menu.layouts {
            let (id, text) = (format!("layout:{name}"), name.replace('&', "&&"));
            let used = *name == menu.layout;
            layouts.append(&CheckMenuItem::with_id(id, text, true, used, None))?;
        }
        submenu.append(&layouts)?;
    }
    submenu.append(&CheckMenuItem::with_id(
        "edit-layout",
        "Editar disposición",
        menu.any,
        menu.editing,
        None,
    ))?;
    let close = if menu.layout.is_empty() {
        "Cerrar todos"
    } else {
        "Cerrar la disposición"
    };
    submenu.append(&MenuItem::with_id("close-widgets", close, menu.any, None))?;
    submenu.append(&MenuItem::with_id("widgets", "Administrar", true, None))
}

pub struct Tray {
    icon: TrayIcon,
    pause: MenuItem,
    widgets: Submenu,
    /// `None` when forgotten, so the next `set_widgets` rebuilds the submenu.
    shown: Option<WidgetMenu>,
    look: Look,
}

impl Tray {
    pub fn install() -> Result<Self, Box<dyn Error>> {
        let item = |id: &str, label: &str| MenuItem::with_id(id, label, true, None);
        let pause = item("pause", "Pausar");
        let widgets = Submenu::new("Widgets", true);
        fill(&widgets, &WidgetMenu::default())?;
        let menu = Menu::with_items(&[
            &item("show", "Abrir"),
            &item("settings", "Configuración"),
            &widgets,
            &pause,
            &PredefinedMenuItem::separator(),
            &item("quit", "Salir"),
        ])?;
        let look = Look::current(Level::None, false);
        let icon = TrayIconBuilder::new()
            .with_icon(look.icon()?)
            .with_menu(Box::new(menu))
            .with_menu_on_left_click(false)
            .build()?;
        MenuEvent::set_event_handler(Some(std::sync::Arc::new(|event: MenuEvent| {
            desktop::post(event.id().as_ref())
        })));
        TrayIconEvent::set_event_handler(Some(|event: TrayIconEvent| match event {
            TrayIconEvent::Enter { .. } => desktop::post("enter"),
            TrayIconEvent::Move { .. } => desktop::post("hover"),
            TrayIconEvent::Leave { .. } => desktop::post("leave"),
            TrayIconEvent::Click {
                button,
                button_state,
                ..
            } => {
                desktop::post("dismiss");
                if button == MouseButton::Left && button_state == MouseButtonState::Up {
                    desktop::post("show");
                }
            }
            _ => {}
        }));
        Ok(Self {
            icon,
            pause,
            widgets,
            shown: None,
            look,
        })
    }

    /// Redraws only when the level, the theme or the scale changed.
    pub fn update(&mut self, level: Level, paused: bool) {
        let look = Look::current(level, paused);
        if look == self.look {
            return;
        }
        if look.paused != self.look.paused {
            self.pause
                .set_text(if paused { "Reanudar" } else { "Pausar" });
        }
        if let Ok(icon) = look.icon()
            && self.icon.set_icon(Some(icon)).is_ok()
        {
            self.look = look;
        }
    }

    /// Rebuilds the Widgets submenu, only when something changed.
    pub fn set_widgets(&mut self, menu: WidgetMenu) {
        if self.shown.as_ref() != Some(&menu) && fill(&self.widgets, &menu).is_ok() {
            self.shown = Some(menu);
        }
    }

    /// Makes the next `set_widgets` rebuild even with the same list. Windows
    /// toggles the check by itself on click, so the menu can drift from it.
    pub fn forget_widgets(&mut self) {
        self.shown = None;
    }

    pub fn rect(&self) -> Option<Rect> {
        self.icon.rect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn skin(folder: &str, name: &str, open: bool) -> SkinItem {
        SkinItem {
            folder: folder.to_string(),
            pack: String::new(),
            name: name.to_string(),
            open,
        }
    }

    #[test]
    fn entries_double_the_ampersand_and_check_only_open_skins() {
        let skins = [skin("red", "Red", false), skin("local/a", "A & B", true)];
        assert_eq!(
            entries(&skins),
            [
                ("widget:red".to_string(), "Red".to_string(), false),
                ("widget:local/a".to_string(), "A && B".to_string(), true),
            ]
        );
    }

    #[test]
    fn entries_are_empty_without_skins() {
        assert!(entries(&[]).is_empty());
    }
}
