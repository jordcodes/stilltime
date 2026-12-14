use gpui::{
    App, AssetSource, Bounds, ClickEvent, ClipboardItem, Context, CursorStyle, Div, Element,
    ElementId, ElementInputHandler, Entity, EntityInputHandler, FocusHandle, Focusable, FontWeight,
    Global, GlobalElementId, InteractiveElement, IntoElement, KeyBinding, LayoutId, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, PaintQuad, ParentElement, Pixels, Point, Render,
    Role, ShapedLine, SharedString, StatefulInteractiveElement, Style, Styled, Svg, TextAlign,
    TextRun, UTF16Selection, UnderlineStyle, Window, actions, div, fill, point, prelude::*, px,
    relative, rgb, rgba, size, svg,
};
use std::{borrow::Cow, ops::Range};

actions!(
    text_field,
    [
        Backspace,
        Delete,
        Left,
        Right,
        SelectLeft,
        SelectRight,
        SelectAll,
        Home,
        End,
        SelectHome,
        SelectEnd,
        Paste,
        Cut,
        Copy,
        Tab,
        TabPrev,
    ]
);

#[derive(Clone, Copy)]
pub struct ThemeGlobal(pub bool);
impl Global for ThemeGlobal {}

#[derive(Clone, Copy)]
pub struct Palette {
    pub bg: u32,
    pub surface: u32,
    pub line: u32,
    pub hover: u32,
    pub ink: u32,
    pub muted: u32,
    pub selected: u32,
    pub accent: u32,
    pub accent_hover: u32,
    pub accent_active: u32,
    pub accent_ink: u32,
    pub warning: u32,
    pub overtime: u32,
}

impl Palette {
    pub const fn for_mode(dark: bool) -> Self {
        if dark {
            Self {
                bg: 0x1d2327,
                surface: 0x161b1e,
                line: 0x354147,
                hover: 0x263036,
                ink: 0xf1f5f5,
                muted: 0xaebbc0,
                selected: 0x18443d,
                accent: 0x76dac2,
                accent_hover: 0x92e4cf,
                accent_active: 0x55bea7,
                accent_ink: 0x102b28,
                warning: 0xffc353,
                overtime: 0xff7777,
            }
        } else {
            Self {
                bg: 0xf6f8f9,
                surface: 0xffffff,
                line: 0xdce3e6,
                hover: 0xe9eef0,
                ink: 0x17272d,
                muted: 0x52636c,
                selected: 0xd9f1ea,
                accent: 0x086b5e,
                accent_hover: 0x07594f,
                accent_active: 0x06463e,
                accent_ink: 0xffffff,
                warning: 0x995600,
                overtime: 0xbe3030,
            }
        }
    }
}

pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> gpui::Result<Option<Cow<'static, [u8]>>> {
        let bytes: Option<&'static [u8]> = match path {
            "mark-ring.svg" => Some(include_bytes!("../../assets/mark-ring.svg")),
            "icons/calendar.svg" => Some(include_bytes!("../../assets/icons/calendar.svg")),
            "icons/check.svg" => Some(include_bytes!("../../assets/icons/check.svg")),
            "icons/chevron-left.svg" => Some(include_bytes!("../../assets/icons/chevron-left.svg")),
            "icons/chevron-right.svg" => {
                Some(include_bytes!("../../assets/icons/chevron-right.svg"))
            }
            "icons/eye-off.svg" => Some(include_bytes!("../../assets/icons/eye-off.svg")),
            "icons/eye.svg" => Some(include_bytes!("../../assets/icons/eye.svg")),
            "icons/monitor.svg" => Some(include_bytes!("../../assets/icons/monitor.svg")),
            "icons/pause.svg" => Some(include_bytes!("../../assets/icons/pause.svg")),
            "icons/pencil.svg" => Some(include_bytes!("../../assets/icons/pencil.svg")),
            "icons/pin.svg" => Some(include_bytes!("../../assets/icons/pin.svg")),
            "icons/play.svg" => Some(include_bytes!("../../assets/icons/play.svg")),
            "icons/rotate-ccw.svg" => Some(include_bytes!("../../assets/icons/rotate-ccw.svg")),
            "icons/settings.svg" => Some(include_bytes!("../../assets/icons/settings.svg")),
            "icons/sidebar.svg" => Some(include_bytes!("../../assets/icons/sidebar.svg")),
            _ => None,
        };
        Ok(bytes.map(Cow::Borrowed))
    }

    fn list(&self, _path: &str) -> gpui::Result<Vec<SharedString>> {
        Ok(vec![])
    }
}

pub fn icon(path: &'static str) -> Svg {
    svg().path(path).size(px(16.)).flex_shrink_0()
}

pub fn bind_keys(cx: &mut App) {
    let mut bindings = vec![
        KeyBinding::new("backspace", Backspace, Some("TextField")),
        KeyBinding::new("delete", Delete, Some("TextField")),
        KeyBinding::new("left", Left, Some("TextField")),
        KeyBinding::new("right", Right, Some("TextField")),
        KeyBinding::new("shift-left", SelectLeft, Some("TextField")),
        KeyBinding::new("shift-right", SelectRight, Some("TextField")),
        KeyBinding::new("home", Home, Some("TextField")),
        KeyBinding::new("end", End, Some("TextField")),
        KeyBinding::new("shift-home", SelectHome, Some("TextField")),
        KeyBinding::new("shift-end", SelectEnd, Some("TextField")),
        KeyBinding::new("tab", Tab, Some("TextField")),
        KeyBinding::new("shift-tab", TabPrev, Some("TextField")),
    ];
    #[cfg(target_os = "macos")]
    bindings.extend([
        KeyBinding::new("cmd-a", SelectAll, Some("TextField")),
        KeyBinding::new("cmd-v", Paste, Some("TextField")),
        KeyBinding::new("cmd-c", Copy, Some("TextField")),
        KeyBinding::new("cmd-x", Cut, Some("TextField")),
        KeyBinding::new("cmd-left", Home, Some("TextField")),
        KeyBinding::new("cmd-right", End, Some("TextField")),
        KeyBinding::new("cmd-shift-left", SelectHome, Some("TextField")),
        KeyBinding::new("cmd-shift-right", SelectEnd, Some("TextField")),
    ]);
    #[cfg(not(target_os = "macos"))]
    bindings.extend([
        KeyBinding::new("ctrl-a", SelectAll, Some("TextField")),
        KeyBinding::new("ctrl-v", Paste, Some("TextField")),
        KeyBinding::new("ctrl-c", Copy, Some("TextField")),
        KeyBinding::new("ctrl-x", Cut, Some("TextField")),
    ]);
    cx.bind_keys(bindings);
}

struct TooltipView {
    text: &'static str,
}

impl Render for TooltipView {
    fn render(&mut self, _w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let dark = cx.try_global::<ThemeGlobal>().is_some_and(|t| t.0);
        let p = Palette::for_mode(dark);
        div()
            .px_2()
            .py_1()
            .rounded_md()
            .bg(rgb(p.surface))
            .border_1()
            .border_color(rgb(p.line))
            .text_xs()
            .text_color(rgb(p.ink))
            .shadow_sm()
            .child(self.text)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Variant {
    Outline,
    Ghost,
    Primary,
}

type ClickHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

pub struct Button {
    id: ElementId,
    palette: Palette,
    label: Option<SharedString>,
    leading_icon: Option<&'static str>,
    trailing_icon: Option<&'static str>,
    tooltip_text: Option<&'static str>,
    variant: Variant,
    selected: bool,
    disabled: bool,
    expanded: Option<bool>,
    width: Option<Pixels>,
    height: Pixels,
    square: bool,
    compact_text: bool,
    on_click: Option<ClickHandler>,
}

impl Button {
    pub fn new(id: impl Into<ElementId>, palette: Palette) -> Self {
        Self {
            id: id.into(),
            palette,
            label: None,
            leading_icon: None,
            trailing_icon: None,
            tooltip_text: None,
            variant: Variant::Outline,
            selected: false,
            disabled: false,
            expanded: None,
            width: None,
            height: px(36.),
            square: false,
            compact_text: false,
            on_click: None,
        }
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn icon(mut self, path: &'static str) -> Self {
        self.leading_icon = Some(path);
        self
    }

    pub fn trailing_icon(mut self, path: &'static str) -> Self {
        self.trailing_icon = Some(path);
        self
    }

    pub fn tooltip(mut self, text: &'static str) -> Self {
        self.tooltip_text = Some(text);
        self
    }

    pub fn primary(mut self) -> Self {
        self.variant = Variant::Primary;
        self
    }

    pub fn ghost(mut self) -> Self {
        self.variant = Variant::Ghost;
        self
    }

    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn aria_expanded(mut self, expanded: bool) -> Self {
        self.expanded = Some(expanded);
        self
    }

    pub fn w(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    pub fn h(mut self, height: Pixels) -> Self {
        self.height = height;
        self
    }

    pub fn square(mut self, size: Pixels) -> Self {
        self.width = Some(size);
        self.height = size;
        self.square = true;
        self
    }

    pub fn compact_text(mut self) -> Self {
        self.compact_text = true;
        self
    }

    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Box::new(handler));
        self
    }
}

impl IntoElement for Button {
    type Element = gpui::Stateful<Div>;

    fn into_element(self) -> Self::Element {
        let p = self.palette;
        let (bg, fg, border, hover_bg, active_bg) = match self.variant {
            Variant::Primary => (
                Some(p.accent),
                p.accent_ink,
                None,
                p.accent_hover,
                p.accent_active,
            ),
            Variant::Ghost if self.selected => {
                (Some(p.selected), p.accent, None, p.selected, p.line)
            }
            Variant::Ghost => (None, p.ink, None, p.hover, p.line),
            Variant::Outline if self.selected => (
                Some(p.selected),
                p.accent,
                Some(p.accent),
                p.selected,
                p.line,
            ),
            Variant::Outline => (Some(p.surface), p.ink, Some(p.line), p.hover, p.line),
        };
        let aria_label = self
            .label
            .clone()
            .or_else(|| self.tooltip_text.map(SharedString::new_static));
        let mut el = div()
            .id(self.id)
            .role(Role::Button)
            .flex()
            .items_center()
            .justify_center()
            .gap_2()
            .h(self.height)
            .rounded(px(7.))
            .font_weight(FontWeight::MEDIUM)
            .text_color(rgb(fg))
            .flex_shrink_0()
            .when(self.compact_text, |d| d.text_xs())
            .when(!self.square, |d| d.px_3())
            .when_some(self.width, |d, width| d.w(width))
            .when_some(bg, |d, color| d.bg(rgb(color)))
            .when_some(border, |d, color| d.border_1().border_color(rgb(color)))
            .when_some(aria_label, |d, label| d.aria_label(label))
            .when_some(self.expanded, |d, expanded| d.aria_expanded(expanded))
            .when(self.disabled, |d| d.opacity(0.45))
            .when(!self.disabled, |d| {
                d.cursor_pointer()
                    .hover(move |d| d.bg(rgb(hover_bg)))
                    .active(move |d| d.bg(rgb(active_bg)))
            });
        if let Some(tip) = self.tooltip_text {
            el = el.tooltip(move |_, cx| cx.new(|_| TooltipView { text: tip }).into());
        }
        if !self.disabled
            && let Some(handler) = self.on_click
        {
            el = el.on_click(handler);
        }
        if let Some(path) = self.leading_icon {
            el = el.child(icon(path).text_color(rgb(fg)));
        }
        if let Some(label) = self.label {
            el = el.child(label);
        }
        if let Some(path) = self.trailing_icon {
            el = el.child(icon(path).text_color(rgb(fg)));
        }
        el
    }
}

pub struct TextField {
    focus_handle: FocusHandle,
    content: SharedString,
    selected_range: Range<usize>,
    selection_reversed: bool,
    marked_range: Option<Range<usize>>,
    last_layout: Option<ShapedLine>,
    last_bounds: Option<Bounds<Pixels>>,
    offset_x: Pixels,
    is_selecting: bool,
    select_on_focus: bool,
}

impl TextField {
    pub fn new(initial: String, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let len = initial.len();
        let focus_handle = cx.focus_handle().tab_stop(true);
        cx.on_focus(&focus_handle, window, |s: &mut Self, _, cx| {
            if s.select_on_focus {
                s.selected_range = 0..s.content.len();
                s.selection_reversed = false;
            }
            cx.notify()
        })
        .detach();
        cx.on_blur(&focus_handle, window, |_, _, cx| cx.notify())
            .detach();
        #[cfg(target_os = "macos")]
        {
            let handle = window.window_handle();
            cx.observe_self(move |_, cx| {
                cx.defer(move |cx| {
                    let _ = handle.update(cx, |_, window, _| {
                        crate::display::invalidate(window);
                    });
                });
            })
            .detach();
        }
        Self {
            focus_handle,
            content: initial.into(),
            selected_range: len..len,
            selection_reversed: false,
            marked_range: None,
            last_layout: None,
            last_bounds: None,
            offset_x: px(0.),
            is_selecting: false,
            select_on_focus: false,
        }
    }

    pub fn replaceable(initial: String, w: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            select_on_focus: true,
            ..Self::new(initial, w, cx)
        }
    }

    pub fn value(&self) -> &str {
        self.content.as_ref()
    }

    fn left(&mut self, _: &Left, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            self.move_to(self.prev_char(self.cursor_offset()), window, cx);
        } else {
            self.move_to(self.selected_range.start, window, cx);
        }
    }

    fn right(&mut self, _: &Right, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            self.move_to(self.next_char(self.selected_range.end), window, cx);
        } else {
            self.move_to(self.selected_range.end, window, cx);
        }
    }

    fn select_left(&mut self, _: &SelectLeft, window: &mut Window, cx: &mut Context<Self>) {
        self.select_to(self.prev_char(self.cursor_offset()), window, cx);
    }

    fn select_right(&mut self, _: &SelectRight, window: &mut Window, cx: &mut Context<Self>) {
        self.select_to(self.next_char(self.cursor_offset()), window, cx);
    }

    fn select_all(&mut self, _: &SelectAll, window: &mut Window, cx: &mut Context<Self>) {
        self.move_to(0, window, cx);
        self.select_to(self.content.len(), window, cx);
    }

    fn home(&mut self, _: &Home, window: &mut Window, cx: &mut Context<Self>) {
        self.move_to(0, window, cx);
    }

    fn end(&mut self, _: &End, window: &mut Window, cx: &mut Context<Self>) {
        self.move_to(self.content.len(), window, cx);
    }

    fn select_home(&mut self, _: &SelectHome, window: &mut Window, cx: &mut Context<Self>) {
        self.select_to(0, window, cx);
    }

    fn select_end(&mut self, _: &SelectEnd, window: &mut Window, cx: &mut Context<Self>) {
        self.select_to(self.content.len(), window, cx);
    }

    fn backspace(&mut self, _: &Backspace, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            let prev = self.prev_char(self.cursor_offset());
            if prev == self.cursor_offset() {
                return;
            }
            self.select_to(prev, window, cx);
        }
        self.replace_text_in_range(None, "", window, cx);
    }

    fn delete(&mut self, _: &Delete, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            let next = self.next_char(self.cursor_offset());
            if next == self.cursor_offset() {
                return;
            }
            self.select_to(next, window, cx);
        }
        self.replace_text_in_range(None, "", window, cx);
    }

    fn paste(&mut self, _: &Paste, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
            let single_line = text.replace(['\r', '\n'], " ");
            self.replace_text_in_range(None, &single_line, window, cx);
        }
    }

    fn copy(&mut self, _: &Copy, _: &mut Window, cx: &mut Context<Self>) {
        if !self.selected_range.is_empty() {
            cx.write_to_clipboard(ClipboardItem::new_string(
                self.content[self.selected_range.clone()].to_string(),
            ));
        }
    }

    fn cut(&mut self, _: &Cut, window: &mut Window, cx: &mut Context<Self>) {
        if !self.selected_range.is_empty() {
            cx.write_to_clipboard(ClipboardItem::new_string(
                self.content[self.selected_range.clone()].to_string(),
            ));
            self.replace_text_in_range(None, "", window, cx);
        }
    }

    fn tab(&mut self, _: &Tab, window: &mut Window, cx: &mut Context<Self>) {
        window.focus_next(cx);
    }

    fn tab_prev(&mut self, _: &TabPrev, window: &mut Window, cx: &mut Context<Self>) {
        window.focus_prev(cx);
    }

    fn on_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let first = !self.focus_handle.is_focused(window);
        window.focus(&self.focus_handle, cx);
        if event.click_count >= 2 || (first && self.select_on_focus) {
            self.is_selecting = false;
            self.move_to(0, window, cx);
            self.select_to(self.content.len(), window, cx);
            return;
        }
        self.is_selecting = true;
        let idx = self.index_for_mouse_position(event.position);
        if event.modifiers.shift {
            self.select_to(idx, window, cx);
        } else {
            self.move_to(idx, window, cx);
        }
    }

    fn on_mouse_up(&mut self, _: &MouseUpEvent, _: &mut Window, _: &mut Context<Self>) {
        self.is_selecting = false;
    }

    fn on_mouse_move(
        &mut self,
        event: &MouseMoveEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.is_selecting {
            self.select_to(self.index_for_mouse_position(event.position), window, cx);
        }
    }

    fn move_to(&mut self, offset: usize, window: &Window, cx: &mut Context<Self>) {
        self.selected_range = offset..offset;
        self.selection_reversed = false;
        window.notify_text_selection_changed(&self.focus_handle);
        cx.notify();
    }

    fn select_to(&mut self, offset: usize, window: &Window, cx: &mut Context<Self>) {
        if self.selection_reversed {
            self.selected_range.start = offset;
        } else {
            self.selected_range.end = offset;
        }
        if self.selected_range.end < self.selected_range.start {
            self.selection_reversed = !self.selection_reversed;
            self.selected_range = self.selected_range.end..self.selected_range.start;
        }
        window.notify_text_selection_changed(&self.focus_handle);
        cx.notify();
    }

    fn cursor_offset(&self) -> usize {
        if self.selection_reversed {
            self.selected_range.start
        } else {
            self.selected_range.end
        }
    }

    fn index_for_mouse_position(&self, position: Point<Pixels>) -> usize {
        if self.content.is_empty() {
            return 0;
        }
        let (Some(bounds), Some(line)) = (self.last_bounds.as_ref(), self.last_layout.as_ref())
        else {
            return 0;
        };
        if position.y < bounds.top() {
            return 0;
        }
        if position.y > bounds.bottom() {
            return self.content.len();
        }
        line.closest_index_for_x(position.x - bounds.left() + self.offset_x)
    }

    fn prev_char(&self, offset: usize) -> usize {
        self.content[..offset]
            .char_indices()
            .next_back()
            .map_or(0, |(idx, _)| idx)
    }

    fn next_char(&self, offset: usize) -> usize {
        self.content[offset..]
            .chars()
            .next()
            .map_or(self.content.len(), |ch| offset + ch.len_utf8())
    }

    fn offset_from_utf16(&self, offset: usize) -> usize {
        let mut utf8 = 0;
        let mut utf16 = 0;
        for ch in self.content.chars() {
            if utf16 >= offset {
                break;
            }
            utf16 += ch.len_utf16();
            utf8 += ch.len_utf8();
        }
        utf8
    }

    fn offset_to_utf16(&self, offset: usize) -> usize {
        let mut utf16 = 0;
        let mut utf8 = 0;
        for ch in self.content.chars() {
            if utf8 >= offset {
                break;
            }
            utf8 += ch.len_utf8();
            utf16 += ch.len_utf16();
        }
        utf16
    }

    fn range_to_utf16(&self, range: &Range<usize>) -> Range<usize> {
        self.offset_to_utf16(range.start)..self.offset_to_utf16(range.end)
    }

    fn range_from_utf16(&self, range_utf16: &Range<usize>) -> Range<usize> {
        self.offset_from_utf16(range_utf16.start)..self.offset_from_utf16(range_utf16.end)
    }
}

impl EntityInputHandler for TextField {
    fn text_for_range(
        &mut self,
        range_utf16: Range<usize>,
        actual_range: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        let range = self.range_from_utf16(&range_utf16);
        actual_range.replace(self.range_to_utf16(&range));
        Some(self.content[range].to_string())
    }

    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        Some(UTF16Selection {
            range: self.range_to_utf16(&self.selected_range),
            reversed: self.selection_reversed,
        })
    }

    fn set_selected_text_range(
        &mut self,
        range_utf16: Range<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.selected_range = self.range_from_utf16(&range_utf16);
        self.selection_reversed = false;
        window.notify_text_selection_changed(&self.focus_handle);
        cx.notify();
    }

    fn text_length_utf16(&mut self, _: &mut Window, _: &mut Context<Self>) -> Option<usize> {
        Some(self.content.encode_utf16().count())
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        self.marked_range.as_ref().map(|r| self.range_to_utf16(r))
    }

    fn unmark_text(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.marked_range = None;
        window.notify_text_input_changed(&self.focus_handle);
        cx.notify();
    }

    fn replace_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = range_utf16
            .as_ref()
            .map(|r| self.range_from_utf16(r))
            .or_else(|| self.marked_range.clone())
            .unwrap_or_else(|| self.selected_range.clone());
        let cleaned = new_text.replace(['\r', '\n'], "");
        self.content =
            (self.content[..range.start].to_owned() + &cleaned + &self.content[range.end..]).into();
        let caret = range.start + cleaned.len();
        self.selected_range = caret..caret;
        self.selection_reversed = false;
        self.marked_range = None;
        window.notify_text_input_changed(&self.focus_handle);
        cx.notify();
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        new_selected_range_utf16: Option<Range<usize>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = range_utf16
            .as_ref()
            .map(|r| self.range_from_utf16(r))
            .or_else(|| self.marked_range.clone())
            .unwrap_or_else(|| self.selected_range.clone());
        self.content =
            (self.content[..range.start].to_owned() + new_text + &self.content[range.end..]).into();
        self.marked_range =
            (!new_text.is_empty()).then_some(range.start..range.start + new_text.len());
        let start_utf16 = self.offset_to_utf16(range.start);
        let len_utf16 = new_text.encode_utf16().count();
        self.selected_range = new_selected_range_utf16
            .map(|sel| {
                self.range_from_utf16(
                    &(start_utf16 + sel.start.min(len_utf16)..start_utf16 + sel.end.min(len_utf16)),
                )
            })
            .unwrap_or_else(|| range.start + new_text.len()..range.start + new_text.len());
        self.selection_reversed = false;
        window.notify_text_input_changed(&self.focus_handle);
        cx.notify();
    }

    fn bounds_for_range(
        &mut self,
        range_utf16: Range<usize>,
        bounds: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let line = self.last_layout.as_ref()?;
        if line.text != self.content {
            return None;
        }
        let range = self.range_from_utf16(&range_utf16);
        Some(Bounds::from_corners(
            point(
                bounds.left() - self.offset_x + line.x_for_index(range.start),
                bounds.top(),
            ),
            point(
                bounds.left() - self.offset_x + line.x_for_index(range.end),
                bounds.bottom(),
            ),
        ))
    }

    fn selection_bounds_for_range(
        &mut self,
        range_utf16: Range<usize>,
        bounds: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<Bounds<Pixels>> {
        self.bounds_for_range(range_utf16, bounds, window, cx)
            .into_iter()
            .collect()
    }

    fn character_index_for_point(
        &mut self,
        point: Point<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        let line_point = self.last_bounds?.localize(&point)?;
        let line = self.last_layout.as_ref()?;
        if line.text != self.content {
            return None;
        }
        Some(self.offset_to_utf16(line.closest_index_for_x(line_point.x + self.offset_x)))
    }
}

impl Focusable for TextField {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

struct FieldElement {
    input: Entity<TextField>,
    accent: u32,
}

struct FieldPrepaint {
    offset_x: Pixels,
    line: Option<ShapedLine>,
    cursor: Option<PaintQuad>,
    selection: Option<PaintQuad>,
}

impl Element for FieldElement {
    type RequestLayoutState = ();
    type PrepaintState = FieldPrepaint;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&gpui::InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let mut style = Style::default();
        style.size.width = relative(1.).into();
        style.size.height = window.line_height().into();
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&gpui::InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let input = self.input.read(cx);
        let content = input.content.clone();
        let selected_range = input.selected_range.clone();
        let cursor = input.cursor_offset();
        let style = window.text_style();
        let run = TextRun {
            len: content.len(),
            font: style.font(),
            color: style.color,
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let runs = if let Some(marked) = input.marked_range.as_ref() {
            vec![
                TextRun {
                    len: marked.start,
                    ..run.clone()
                },
                TextRun {
                    len: marked.end - marked.start,
                    underline: Some(UnderlineStyle {
                        color: Some(run.color),
                        thickness: px(1.),
                        wavy: false,
                    }),
                    ..run.clone()
                },
                TextRun {
                    len: content.len().saturating_sub(marked.end),
                    ..run
                },
            ]
            .into_iter()
            .filter(|r| r.len > 0)
            .collect()
        } else if content.is_empty() {
            vec![]
        } else {
            vec![run]
        };
        let font_size = style.font_size.to_pixels(window.rem_size());
        let line = window
            .text_system()
            .shape_line(content, font_size, &runs, None);
        // Keep the caret visible in narrow title fields, including during IME input.
        let offset_x = if input.focus_handle.is_focused(window) {
            let x = line.x_for_index(cursor);
            let width = (bounds.size.width - px(2.)).max(px(0.));
            input
                .offset_x
                .min(x)
                .min(line.width - width)
                .max(x - width)
                .max(px(0.))
        } else {
            px(0.)
        };
        let left = bounds.left() - offset_x;
        let (selection, cursor_quad) = if selected_range.is_empty() {
            let x = line.x_for_index(cursor);
            (
                None,
                Some(fill(
                    Bounds::new(
                        point(left + x, bounds.top()),
                        size(px(2.), bounds.size.height),
                    ),
                    rgb(self.accent),
                )),
            )
        } else {
            (
                Some(fill(
                    Bounds::from_corners(
                        point(left + line.x_for_index(selected_range.start), bounds.top()),
                        point(left + line.x_for_index(selected_range.end), bounds.bottom()),
                    ),
                    rgba((self.accent << 8) | 0x44),
                )),
                None,
            )
        };
        FieldPrepaint {
            offset_x,
            line: Some(line),
            cursor: cursor_quad,
            selection,
        }
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&gpui::InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let focus_handle = self.input.read(cx).focus_handle.clone();
        window.handle_input(
            &focus_handle,
            ElementInputHandler::new(bounds, self.input.clone()),
            cx,
        );
        if focus_handle.is_focused(window)
            && let Some(selection) = prepaint.selection.take()
        {
            window.paint_quad(selection);
        }
        if let Some(line) = prepaint.line.take() {
            let _ = line.paint(
                point(bounds.left() - prepaint.offset_x, bounds.top()),
                window.line_height(),
                TextAlign::Left,
                None,
                window,
                cx,
            );
            self.input.update(cx, |input, _| {
                input.last_layout = Some(line);
                input.last_bounds = Some(bounds);
                input.offset_x = prepaint.offset_x;
            });
        }
        if focus_handle.is_focused(window)
            && let Some(cursor) = prepaint.cursor.take()
        {
            window.paint_quad(cursor);
        }
    }
}

impl Render for TextField {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let dark = cx.try_global::<ThemeGlobal>().is_some_and(|t| t.0);
        let p = Palette::for_mode(dark);
        let focused = self.focus_handle.is_focused(window);
        div()
            .key_context("TextField")
            .track_focus(&self.focus_handle)
            .cursor(CursorStyle::IBeam)
            .on_action(cx.listener(Self::backspace))
            .on_action(cx.listener(Self::delete))
            .on_action(cx.listener(Self::left))
            .on_action(cx.listener(Self::right))
            .on_action(cx.listener(Self::select_left))
            .on_action(cx.listener(Self::select_right))
            .on_action(cx.listener(Self::select_all))
            .on_action(cx.listener(Self::home))
            .on_action(cx.listener(Self::end))
            .on_action(cx.listener(Self::select_home))
            .on_action(cx.listener(Self::select_end))
            .on_action(cx.listener(Self::paste))
            .on_action(cx.listener(Self::cut))
            .on_action(cx.listener(Self::copy))
            .on_action(cx.listener(Self::tab))
            .on_action(cx.listener(Self::tab_prev))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::on_mouse_down))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_mouse_up))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::on_mouse_up))
            .on_mouse_move(cx.listener(Self::on_mouse_move))
            .w_full()
            .h(px(36.))
            .px_3()
            .flex()
            .items_center()
            .overflow_hidden()
            .rounded(px(7.))
            .bg(rgb(p.surface))
            .border_1()
            .border_color(rgb(if focused { p.accent } else { p.line }))
            .text_size(px(15.))
            .line_height(px(20.))
            .text_color(rgb(p.ink))
            .child(FieldElement {
                input: cx.entity(),
                accent: p.accent,
            })
    }
}
