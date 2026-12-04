use super::{assets::icon, theme::Palette};
use gpui_kit::{
    base::motion::{self, Transition},
    component::{
        Disableable, Sizable,
        button::{Button, ButtonCustomVariant, ButtonVariants},
    },
    prelude::*,
    *,
};
use std::time::Duration;

#[derive(IntoElement)]
pub(super) struct IconButton {
    id: ElementId,
    name: String,
    button: Button,
    palette: Palette,
    disabled: bool,
    quiet: bool,
    active: bool,
    danger: bool,
    box_size: f32,
    glyph_size: f32,
}

impl IconButton {
    pub fn new(
        id: impl Into<ElementId>,
        name: &str,
        label: impl AsRef<str>,
        palette: Palette,
    ) -> Self {
        let id = id.into();
        let label = label.as_ref();
        Self {
            button: Button::new(id.clone())
                .accessibility_label(label.to_owned())
                .tooltip(label.to_owned())
                .size(px(32.))
                .p(px(0.))
                .rounded(px(7.)),
            id,
            name: name.into(),
            palette,
            disabled: false,
            quiet: false,
            active: false,
            danger: false,
            box_size: 32.,
            glyph_size: 16.,
        }
    }
    pub fn quiet(mut self) -> Self {
        self.quiet = true;
        self
    }
    pub fn active(mut self, active: bool) -> Self {
        self.active = active;
        self
    }
    pub fn danger(mut self) -> Self {
        self.danger = true;
        self
    }
    pub fn compact(mut self) -> Self {
        self.box_size = 26.;
        self.glyph_size = 14.5;
        self.button = self.button.size(px(26.)).rounded(px(6.));
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self.button = self.button.disabled(disabled);
        self
    }
    pub fn on_click(
        mut self,
        listener: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.button = self.button.on_click(listener);
        self
    }
}

impl RenderOnce for IconButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let channel =
            |name: &str| ElementId::NamedChild(self.id.clone().into(), name.to_owned().into());
        let state = window.use_keyed_state(channel("pointer"), cx, |_, _| (false, false));
        let (hovered, pressed) = *state.read(cx);
        let p = self.palette;
        let clear = Hsla {
            a: 0.,
            ..Hsla::from(rgb(p.hover))
        };
        let danger_hex = p.danger();
        let target = if self.disabled {
            clear
        } else if self.danger && (hovered || pressed) {
            Hsla {
                a: if pressed { 0.22 } else { 0.12 },
                ..rgb(danger_hex).into()
            }
        } else if pressed {
            rgb(p.pressed).into()
        } else if self.active {
            Hsla {
                a: if p.dark { 0.24 } else { 0.13 },
                ..rgb(p.accent).into()
            }
        } else if hovered {
            rgb(p.hover).into()
        } else {
            clear
        };
        let fg_target: Hsla = if self.disabled {
            Hsla {
                a: 0.42,
                ..rgb(p.muted).into()
            }
        } else if self.danger && (hovered || pressed) {
            rgb(danger_hex).into()
        } else if self.active {
            rgb(p.accent).into()
        } else if self.quiet && !hovered && !pressed {
            rgb(p.muted).into()
        } else {
            rgb(p.ink).into()
        };
        let color = motion::transition(
            channel("color"),
            target,
            Transition::new(Duration::from_millis(100)),
            window,
            cx,
        );
        let fg = motion::transition(
            channel("fg"),
            fg_target,
            Transition::new(Duration::from_millis(100)),
            window,
            cx,
        );
        let scale = motion::transition(
            channel("press"),
            if pressed && !self.disabled && !cx.reduce_motion() {
                0.96_f32
            } else {
                1.
            },
            Transition::new(Duration::from_millis(90)),
            window,
            cx,
        );
        let feedback_id = channel("feedback");
        let button = self
            .button
            .custom(
                ButtonCustomVariant::new(cx)
                    .color(color)
                    .foreground(fg)
                    .hover(color)
                    .active(color),
            )
            .child(
                icon(&self.name)
                    .with_size(px(self.glyph_size))
                    .transform(Transformation::scale(size(scale, scale))),
            );
        // Toolkit tooltips own the inner button's hover listener. Observe the
        // fixed-size wrapper so feedback and tooltips can coexist safely.
        div()
            .id(feedback_id)
            .size(px(self.box_size))
            .flex_shrink_0()
            .on_hover({
                let state = state.clone();
                move |hovered, w, c| {
                    state.update(c, |s, _| {
                        s.0 = *hovered;
                        if !hovered {
                            s.1 = false;
                        }
                    });
                    w.refresh();
                }
            })
            .on_mouse_down(MouseButton::Left, {
                let state = state.clone();
                move |_, w, c| {
                    state.update(c, |s, _| s.1 = true);
                    w.refresh();
                }
            })
            .on_mouse_up(MouseButton::Left, {
                let state = state.clone();
                move |_, w, c| {
                    state.update(c, |s, _| s.1 = false);
                    w.refresh();
                }
            })
            .on_mouse_up_out(MouseButton::Left, move |_, w, c| {
                state.update(c, |s, _| s.1 = false);
                w.refresh();
            })
            .child(button)
    }
}
