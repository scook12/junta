mod editor;
mod model;
#[cfg(test)]
mod tests;

pub use model::Collection;

use gpui_kit::assets::IconName;
use gpui_kit::base::SelectableText;
use gpui_kit::component::{
    ActiveTheme, Icon, IndexPath, Sizable,
    button::{Button, ButtonVariants},
    h_flex,
    label::Label,
    list::{List, ListDelegate, ListEvent, ListItem, ListState},
    v_flex,
};
use gpui_kit::{
    App, AppContext, Context, Entity, EventEmitter, FocusHandle, Focusable, FontWeight,
    InteractiveElement, IntoElement, MouseButton, ParentElement, Render, ScrollHandle,
    StatefulInteractiveElement, Styled, Subscription, WeakEntity, Window, div, px,
};
use model::{Content, RecordId, SaveError};

#[derive(Clone, Copy, Debug)]
pub struct CollectionChanged;

pub struct RecordView {
    collection: Collection,
    list: Entity<ListState<RecordRows>>,
    detail_scroll: ScrollHandle,
    _selection: Subscription,
}

impl EventEmitter<CollectionChanged> for RecordView {}

impl RecordView {
    pub fn new(collection: Collection, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let rows = RecordRows(cx.weak_entity());
        let list = cx.new(|cx| {
            let mut list = ListState::new(rows, window, cx);
            list.set_selected_index(collection.selected_row().map(IndexPath::new), window, cx);
            list.scroll_to_selected_item(window, cx);
            list
        });
        let selection = cx.subscribe(&list, |this, _, event, cx| {
            let selected = match event {
                ListEvent::Select(ix) | ListEvent::Confirm(ix) => {
                    this.collection.records.get(ix.row).map(|record| record.id)
                }
                ListEvent::Cancel => None,
            };
            if this.collection.selected != selected {
                this.collection.selected = selected;
                this.detail_scroll.set_offset(Default::default());
                cx.emit(CollectionChanged);
                cx.notify();
            }
        });
        Self {
            collection,
            list,
            detail_scroll: ScrollHandle::new(),
            _selection: selection,
        }
    }

    pub fn collection(&self) -> &Collection {
        &self.collection
    }

    pub fn new_record(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        editor::open(None, window, cx);
    }

    pub fn edit_record(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(record) = self.collection.selected_record() {
            editor::open(Some(record), window, cx);
        }
    }

    fn save(
        &mut self,
        target: Option<RecordId>,
        title: String,
        content: Content,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), SaveError> {
        let previous = self.collection.selected;
        if self.collection.save(target, title, content)? {
            let selected = self.collection.selected_row().map(IndexPath::new);
            self.list.update(cx, |list, cx| {
                list.set_selected_index(selected, window, cx);
                if self.collection.selected != previous {
                    list.scroll_to_selected_item(window, cx);
                }
                cx.notify();
            });
            if self.collection.selected != previous {
                self.detail_scroll.set_offset(Default::default());
            }
            cx.emit(CollectionChanged);
            cx.notify();
        }
        Ok(())
    }

    pub fn detail(&self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let frame = v_flex()
            .id("record-article-scroll")
            .size_full()
            .min_w_0()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.detail_scroll)
            .p_5()
            .text_color(cx.theme().foreground);
        let Some(record) = self.collection.selected_record() else {
            let (title, hint) = if self.collection.records.is_empty() {
                ("No records yet", "Use New record to add a note or URL.")
            } else {
                (
                    "No record selected",
                    "Select a record in the collection to read it here.",
                )
            };
            return frame.child(
                v_flex()
                    .gap_1()
                    .child(
                        Label::new(title)
                            .id("record-empty-heading")
                            .font_weight(FontWeight::SEMIBOLD),
                    )
                    .child(
                        Label::new(hint)
                            .text_sm()
                            .text_color(cx.theme().muted_foreground),
                    ),
            );
        };
        let mut article = v_flex()
            .w_full()
            .min_w_0()
            .max_w(px(680.))
            .gap_3()
            .child(
                v_flex()
                    .gap_1()
                    .child(
                        Label::new(record.title.clone())
                            .id("record-heading")
                            .text_xl()
                            .font_weight(FontWeight::SEMIBOLD),
                    )
                    .child(
                        Label::new(record.content.label())
                            .text_sm()
                            .text_color(cx.theme().muted_foreground),
                    ),
            )
            .child(div().w_full().text_base().child(SelectableText::new(
                ("record-body", record.id),
                record.content.text().to_owned(),
            )));
        if let Content::Url(url) = &record.content {
            let url = url.clone();
            article = article.child(
                h_flex().child(
                    Button::new(("open-record-url", record.id))
                        .link()
                        .small()
                        .label("Open in browser")
                        .accessibility_label("Open URL in browser")
                        .on_click(move |_, _, cx| cx.open_url(&url)),
                ),
            );
        }
        frame.child(article)
    }
}

impl Focusable for RecordView {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.list.focus_handle(cx)
    }
}

impl Render for RecordView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .id("record-collection")
            .size_full()
            .min_w_0()
            .min_h_0()
            .overflow_hidden()
            .child(
                h_flex()
                    .w_full()
                    .px_3()
                    .py_2()
                    .gap_2()
                    .justify_between()
                    .child(
                        Label::new("Collection")
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD),
                    )
                    .child(
                        Label::new(self.collection.records.len().to_string())
                            .text_sm()
                            .text_color(cx.theme().muted_foreground),
                    ),
            )
            .child(div().flex_1().min_h_0().child(List::new(&self.list).p_1()))
    }
}

struct RecordRows(WeakEntity<RecordView>);

impl ListDelegate for RecordRows {
    type Item = ListItem;

    fn items_count(&self, _: usize, cx: &App) -> usize {
        self.0
            .read_with(cx, |view, _| view.collection.records.len())
            .unwrap_or(0)
    }

    fn render_item(
        &mut self,
        ix: IndexPath,
        _: &mut Window,
        cx: &mut Context<ListState<Self>>,
    ) -> Option<Self::Item> {
        let owner = self.0.upgrade()?;
        let record = owner.read(cx).collection.records.get(ix.row)?;
        let icon = match record.content {
            Content::Note(_) => IconName::FileText,
            Content::Url(_) => IconName::Link,
        };
        Some(
            ListItem::new(("record", record.id))
                .h_8()
                .px_2()
                .rounded(cx.theme().radius)
                .accessibility_label(format!("{}, {}", record.title, record.content.label()))
                .child(
                    h_flex()
                        .gap_2()
                        .w_full()
                        .min_w_0()
                        .child(Icon::new(icon).small().flex_shrink_0())
                        .child(
                            div()
                                .min_w_0()
                                .flex_1()
                                .truncate()
                                .text_sm()
                                .child(record.title.clone()),
                        ),
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|list, _, window, cx| list.focus(window, cx)),
                ),
        )
    }

    fn render_empty(
        &mut self,
        _: &mut Window,
        cx: &mut Context<ListState<Self>>,
    ) -> impl IntoElement {
        Label::new("No records")
            .px_2()
            .py_1()
            .text_sm()
            .text_color(cx.theme().muted_foreground)
    }

    // User selection goes through ListEvent. Updating the list after a save must not reenter its owner.
    fn set_selected_index(
        &mut self,
        _: Option<IndexPath>,
        _: &mut Window,
        _: &mut Context<ListState<Self>>,
    ) {
    }
}
