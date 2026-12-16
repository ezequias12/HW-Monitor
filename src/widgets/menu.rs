//! The menu of a widget. Its entries are actions such as `at:<window>:layer:2`,
//! which end up in `App::widget_action`.
use super::window::Id;
use crate::settings::Widget;
use tray_icon::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu};

pub const LAYERS: [&str; 4] = ["Escritorio", "Al fondo", "Normal", "Siempre encima"];
const OPACITIES: [u8; 5] = [100, 80, 60, 40, 20];
const SCALES: [u16; 6] = [50, 75, 100, 125, 150, 200];

pub fn build(
    window: Id,
    title: &str,
    widget: &Widget,
    editing: bool,
) -> tray_icon::menu::Result<Menu> {
    let id = |option: &str, value: usize| format!("at:{window}:{option}:{value}");
    let item = |option: &str, text: &str| MenuItem::with_id(id(option, 0), text, true, None);
    let check = |option: &str, value: usize, text: &str, on: bool| {
        CheckMenuItem::with_id(id(option, value), text, true, on, None)
    };
    let layer = Submenu::new("Capa", true);
    for (i, name) in LAYERS.into_iter().enumerate() {
        layer.append(&check("layer", i, name, widget.layer as usize == i))?;
    }
    let opacity = Submenu::new("Opacidad", true);
    for value in OPACITIES {
        let text = format!("{value} %");
        opacity.append(&check(
            "opacity",
            value.into(),
            &text,
            widget.opacity == value,
        ))?;
    }
    let scale = Submenu::new("Tamaño", true);
    for value in SCALES {
        let text = format!("{value} %");
        scale.append(&check("scale", value.into(), &text, widget.scale == value))?;
    }
    let line = PredefinedMenuItem::separator;
    Menu::with_items(&[
        &MenuItem::new(title.replace('&', "&&"), false, None),
        &line(),
        &layer,
        &opacity,
        &scale,
        &check(
            "locked",
            (!widget.locked).into(),
            "Bloquear posición",
            widget.locked,
        ),
        &check("edit", 0, "Editar disposición", editing),
        &line(),
        &item("reload", "Recargar"),
        &item("folder", "Abrir carpeta"),
        &item("options", "Opciones"),
        &line(),
        &item("close", "Cerrar"),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Layer;
    use tray_icon::menu::MenuItemKind;

    #[test]
    fn marks_the_options_in_use() {
        let mut widget = Widget::new("a");
        (widget.layer, widget.opacity) = (Layer::Top, 60);
        let menu = build(7, "A & B", &widget, false).unwrap();
        let mut on = Vec::new();
        for item in menu.items() {
            if let MenuItemKind::Submenu(list) = item {
                for item in list.items() {
                    if let MenuItemKind::Check(check) = item
                        && check.is_checked()
                    {
                        on.push(check.id().as_ref().to_owned());
                    }
                }
            }
        }
        assert_eq!(on, ["at:7:layer:3", "at:7:opacity:60", "at:7:scale:100"]);
    }
}
