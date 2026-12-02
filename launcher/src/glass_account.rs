use super::*;
use crate::glass_ui::{self as ui, white, Tone};
use horizon_theme::glass::ink;

impl Launcher {
    pub(super) fn glass_account(&mut self, _cx: &mut Context<Self>) -> Div {
        self.glass_who_plays()
    }

    fn glass_who_plays(&self) -> Div {
        let t = self.theme;
        let (uuid, name, status) = match self.accounts.selected() {
            Some(a) => (
                Some(a.uuid.clone()),
                a.name.clone(),
                (Tone::Live, tr("Offline account · local play")),
            ),
            None => (
                None,
                tr("No offline account").to_string(),
                (Tone::Off, tr(account::NEEDS_OWNER)),
            ),
        };
        let head = div()
            .flex_none()
            .size(px(56.))
            .rounded(px(14.))
            .overflow_hidden()
            .child(self.profile_heads.draw(uuid.as_deref(), 56., self.scale, &t));
        div().flex().flex_col().p(px(20.)).child(
            div().flex().items_center().gap(px(16.)).child(head).child(
                div()
                    .flex()
                    .flex_col()
                    .min_w_0()
                    .gap(px(10.))
                    .child(
                        div()
                            .font_family(horizon_theme::glass::DISPLAY_FONT)
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_size(px(22.))
                            .line_height(px(28.))
                            .text_color(white(ink::FULL))
                            .truncate()
                            .child(name),
                    )
                    .child(
                        div()
                            .flex()
                            .items_start()
                            .gap(px(8.))
                            .child(ui::dot(status.0).mt(px(7.)))
                            .child(ui::text(14., FontWeight::NORMAL, 0.65).child(status.1)),
                    ),
            ),
        )
    }
}
