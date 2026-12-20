use nameof::name_of;
use tracing_unwrap::OptionExt;

use crate::{service::FORMS, ui::prelude::*};

pub struct Settings<'a> {
    settings_list_state: ListState,
    form_list_state: ListState,
    active_form_item: Option<&'static FormItem>,
    popup_input_state: Option<PopupInputState<'a>>,
    popup_dropdown_state: Option<PopupDropdownState<'a>>,
    popup_dropdown_bitmask_state: Option<PopupDropdownBitmaskState<'a>>,
    popup_action_confirm: Option<UiAction>,
    is_exit_confirm_visible: bool,
}

impl<'a> Settings<'a> {
    pub fn new() -> Self {
        Self {
            settings_list_state: ListState::default(),
            form_list_state: ListState::default(),
            active_form_item: None,
            popup_input_state: None,
            popup_dropdown_state: None,
            popup_dropdown_bitmask_state: None,
            popup_action_confirm: None,
            is_exit_confirm_visible: false,
        }
    }

    fn render_form(
        &mut self,
        items: &[&'static FormItem],
        data: &FormData,
        original_data: &FormData,
        area: Rect,
        buf: &mut Buffer,
        palette: &Palette,
    ) {
        self.form_list_state.fix_selection(items.len());

        let description_paragraph = self
            .form_list_state
            .selected
            .and_then(|index| items[index].description)
            .map(|desc| {
                Paragraph::new(vec![
                    Line::from("DESCRIPTION").accent(palette),
                    Line::from(desc).muted(palette),
                ])
                .wrap(Wrap { trim: false })
            });

        let v = Layout::vertical(
            [
                Some(Constraint::Length(1)),
                Some(Constraint::Fill(1)),
                description_paragraph.is_some().then_some(Constraint::Length(1)),
                description_paragraph
                    .as_ref()
                    .map(|p| Constraint::Length(p.line_count(area.width) as u16)),
            ]
            .iter()
            .flatten(),
        )
        .split(area);

        let v0_h = Layout::horizontal([
            Constraint::Fill(1),
            Constraint::Length(1),
            Constraint::Fill(1),
            Constraint::Length(2),
        ])
        .split(v[0]);

        Span::from("FIELD").accent(palette).render(v0_h[0], buf);
        Span::from("VALUE").accent(palette).render(v0_h[2], buf);

        let list_builder = ListBuilder::new(|context| {
            let form_item = items[context.index];

            let (original_value, current_value) = match form_item.key {
                FormItemKey::Simple(k) => (
                    original_data
                        .get(k)
                        .cloned()
                        .expect_or_log(format!("original form data not exists: {}", k).as_str()),
                    data.get(k)
                        .cloned()
                        .expect_or_log(format!("form data field not exists: {}", k).as_str()),
                ),
                FormItemKey::Custom { getter, .. } => (getter(original_data), getter(data)),
                FormItemKey::None => (FormValue::Option(None), FormValue::Option(None)),
            };

            let is_changed = original_value != current_value;

            let item = FormItemWidget {
                form_item,
                value: current_value,
                is_selected: context.is_selected,
                is_changed,
            };

            (Themed::new(item, palette), 1)
        });

        let list = ListView::new(list_builder, items.len())
            .infinite_scrolling(false)
            .scrollbar(default_scrollbar(palette));

        list.render(v[1], buf, &mut self.form_list_state);

        if let Some(p) = &description_paragraph {
            p.render(v[3], buf);
        }
    }

    fn handle_form_item_edit(&mut self, form_item: &'static FormItem, value: &FormValue) -> UiAction {
        match &form_item.kind {
            FormItemKind::ReadOnly => UiAction::Consumed,
            FormItemKind::InputOfString
            | FormItemKind::InputOfInt32
            | FormItemKind::InputOfUnsignedInt32
            | FormItemKind::InputOfFloat32
            | FormItemKind::MaskedInputOfString
            | FormItemKind::InputOfBase64
            | FormItemKind::MaskedInputOfBase64 => {
                self.active_form_item = Some(form_item);
                self.popup_input_state = Some(PopupInputState::new(
                    Some(form_item.title),
                    None,
                    form_item.default_format(value),
                ));

                UiAction::Consumed
            }
            FormItemKind::Enum(variants) => {
                self.active_form_item = Some(form_item);
                self.popup_dropdown_state =
                    Some(PopupDropdownState::new(form_item.title, variants, Some(value.clone())));

                UiAction::Consumed
            }
            FormItemKind::BitMask(variants) => {
                self.active_form_item = Some(form_item);
                self.popup_dropdown_bitmask_state = Some(PopupDropdownBitmaskState::new(
                    form_item.title,
                    variants,
                    value.as_u32(),
                ));

                UiAction::Consumed
            }
            FormItemKind::Switch => UiAction::SettingsSubmitFormItem(
                form_item,
                match value {
                    FormValue::Bool(v) => FormValue::Bool(!v),
                    FormValue::Option(Some(b)) if let FormValue::Bool(v) = **b => {
                        FormValue::Option(Some(Box::new(FormValue::Bool(!v))))
                    }
                    FormValue::Option(None) => FormValue::Option(Some(Box::new(FormValue::Bool(true)))),
                    _ => unreachable!(),
                },
            ),
            FormItemKind::Button(handler) => UiAction::SettingsSubmitFormItem(form_item, handler(value)),
            FormItemKind::Action(action) => action.clone(),
            FormItemKind::ActionWithConfirmation(action) => {
                self.popup_action_confirm = Some(action.clone());
                UiAction::Consumed
            }
        }
    }
}

impl<'a> Screen for Settings<'a> {
    fn get_hotkeys(&self, state: &State) -> Vec<Hotkey> {
        match &state.settings_form_state {
            SettingsFormState::Inactive => vec![
                Some(Hotkey::new("↑↓", "scroll")),
                Some(Hotkey::new("enter", "open").alt("→")),
            ],
            SettingsFormState::Loading { .. } => vec![Some(Hotkey::new("esc", "cancel"))],
            SettingsFormState::LoadingFailed { .. } => vec![Some(Hotkey::new("esc", "return"))],
            SettingsFormState::Loaded { .. } if self.popup_input_state.is_some() => {
                vec![Some(Hotkey::new("enter", "submit")), Some(Hotkey::new("esc", "cancel"))]
            }
            SettingsFormState::Loaded { .. } if self.popup_dropdown_state.is_some() => {
                vec![Some(Hotkey::new("enter", "select")), Some(Hotkey::new("esc", "cancel"))]
            }
            SettingsFormState::Loaded { .. } if self.popup_dropdown_bitmask_state.is_some() => {
                vec![
                    Some(Hotkey::new("space", "toggle")),
                    Some(Hotkey::new("enter", "submit")),
                    Some(Hotkey::new("esc", "cancel")),
                ]
            }
            SettingsFormState::Loaded { .. } => vec![
                Some(Hotkey::new("↑↓", "scroll")),
                self.form_list_state
                    .selected
                    .is_some()
                    .then_some(Hotkey::new("enter", "edit")),
                state.settings_form_is_changed.then_some(Hotkey::new("s", "save")),
                state.settings_form_is_changed.then_some(Hotkey::new("r", "reset")),
                Some(Hotkey::new("c", "copy")),
                Some(Hotkey::new("esc", "return").alt("←")),
            ],
            SettingsFormState::Saving { .. } => vec![Some(Hotkey::new("esc", "cancel"))],
        }
        .into_iter()
        .flatten()
        .collect()
    }

    fn handle_event(&mut self, state: &State, event: &Event) -> UiAction {
        // confirm popup
        if self.is_exit_confirm_visible {
            match event {
                Event::Key(KeyEvent {
                    code,
                    kind: KeyEventKind::Press,
                    modifiers,
                    ..
                }) if modifiers.is_empty() => match code {
                    KeyCode::Enter => {
                        self.is_exit_confirm_visible = false;

                        return UiAction::SettingsFormCancel;
                    }
                    KeyCode::Esc => {
                        self.is_exit_confirm_visible = false;
                    }
                    _ => {}
                },
                _ => {}
            }

            return UiAction::Consumed;
        }

        // input popup
        if let Some(popup_input_state) = self.popup_input_state.as_mut() {
            let form_item = self.active_form_item.expect("should be Some");

            match event {
                Event::Key(KeyEvent {
                    code,
                    kind: KeyEventKind::Press,
                    modifiers,
                    ..
                }) if modifiers.is_empty() => match code {
                    KeyCode::Enter => {
                        match handle_popup_input_submit(form_item, popup_input_state) {
                            Ok(value) => {
                                self.active_form_item = None;
                                self.popup_input_state = None;

                                return UiAction::SettingsSubmitFormItem(form_item, value);
                            }
                            Err(e) => {
                                popup_input_state.set_error(e.to_string());
                            }
                        }

                        return UiAction::Consumed;
                    }
                    KeyCode::Esc => {
                        self.active_form_item = None;
                        self.popup_input_state = None;

                        return UiAction::Consumed;
                    }
                    _ => {}
                },
                Event::Paste(text) => {
                    popup_input_state.insert_str(text);
                }
                _ => {}
            }

            let _ = popup_input_state.handle_event(event.clone());

            return UiAction::Consumed;
        }

        // dropdown popup
        if let Some(popup_dropdown_state) = self.popup_dropdown_state.as_mut()
            && let Some(value) = popup_dropdown_state.get_value().cloned()
        {
            let form_item = self.active_form_item.expect("should be Some");
            let is_theme = matches!(
                form_item.key,
                FormItemKey::Simple(k) if k == name_of!(theme in AppUiConfig)
            );

            match event {
                Event::Key(KeyEvent {
                    code,
                    kind: KeyEventKind::Press,
                    modifiers,
                    ..
                }) if modifiers.is_empty() => match code {
                    KeyCode::Enter => {
                        self.active_form_item = None;
                        self.popup_dropdown_state = None;

                        return UiAction::SettingsSubmitFormItem(form_item, value);
                    }
                    KeyCode::Esc => {
                        self.active_form_item = None;
                        self.popup_dropdown_state = None;

                        return if is_theme {
                            UiAction::SettingsPreviewTheme(None)
                        } else {
                            UiAction::Consumed
                        };
                    }
                    _ => {}
                },
                _ => {}
            }

            let moved = popup_dropdown_state.handle_event(event.clone());

            if moved
                && is_theme
                && let Some(FormValue::String(value)) = popup_dropdown_state.get_value()
                && let Ok(theme) = value.parse::<Theme>()
            {
                return UiAction::SettingsPreviewTheme(Some(theme));
            }

            return UiAction::Consumed;
        }

        // bitmask dropdown popup
        if let Some(popup_dropdown_bitmask_state) = self.popup_dropdown_bitmask_state.as_mut() {
            let form_item = self.active_form_item.expect("should be Some");

            match event {
                Event::Key(KeyEvent {
                    code,
                    kind: KeyEventKind::Press,
                    modifiers,
                    ..
                }) if modifiers.is_empty() => match code {
                    KeyCode::Enter => {
                        let value = FormValue::UnsignedInt32(popup_dropdown_bitmask_state.get_value());

                        self.active_form_item = None;
                        self.popup_dropdown_bitmask_state = None;

                        return UiAction::SettingsSubmitFormItem(form_item, value);
                    }
                    KeyCode::Esc => {
                        self.active_form_item = None;
                        self.popup_dropdown_bitmask_state = None;

                        return UiAction::Consumed;
                    }
                    _ => {}
                },
                _ => {}
            }

            let _ = popup_dropdown_bitmask_state.handle_event(event.clone());

            return UiAction::Consumed;
        }

        // action confirm popup
        if self.popup_action_confirm.is_some() {
            match event {
                Event::Key(KeyEvent {
                    code,
                    kind: KeyEventKind::Press,
                    modifiers,
                    ..
                }) => match code {
                    KeyCode::Enter if modifiers.is_empty() => {
                        if let Some(confirmed_action) = self.popup_action_confirm.take() {
                            return confirmed_action;
                        }
                    }
                    KeyCode::Esc if modifiers.is_empty() => {
                        self.popup_action_confirm = None;

                        return UiAction::Consumed;
                    }
                    _ => {}
                },
                _ => {}
            }

            return UiAction::Consumed;
        }

        // default
        if let SettingsFormState::Inactive = state.settings_form_state
            && self
                .settings_list_state
                .handle_navigation_events(event, Some(state.settings_menu.len()))
        {
            return UiAction::Consumed;
        }

        if let SettingsFormState::Loaded {
            form_items: active_form_items,
            ..
        } = &state.settings_form_state
            && self
                .form_list_state
                .handle_navigation_events(event, Some(active_form_items.len()))
        {
            return UiAction::Consumed;
        }

        match event {
            Event::Key(KeyEvent {
                code,
                kind: KeyEventKind::Press,
                modifiers,
                ..
            }) => match (code, &state.settings_form_state) {
                (KeyCode::Enter | KeyCode::Right, SettingsFormState::Inactive) if modifiers.is_empty() => {
                    if let Some(index) = self.settings_list_state.selected
                        && let Some(SettingsItem::Form { id, .. }) = state.settings_menu.get(index)
                    {
                        return UiAction::SettingsSelectForm(*id);
                    }
                }
                (
                    KeyCode::Esc | KeyCode::Left,
                    SettingsFormState::Loading { .. } | SettingsFormState::LoadingFailed { .. },
                ) if modifiers.is_empty() => {
                    return UiAction::SettingsFormCancel;
                }
                (KeyCode::Enter, SettingsFormState::Loaded { id, form_items }) if modifiers.is_empty() => {
                    if self.is_exit_confirm_visible {
                        self.is_exit_confirm_visible = false;

                        return UiAction::SettingsFormCancel;
                    }

                    let index = self.form_list_state.selected.expect("should be Some");
                    let data = state.settings_form_data.as_ref().expect("should be Some");
                    let form_item = form_items[index];

                    let value = match form_item.key {
                        FormItemKey::Simple(k) => data
                            .get(k)
                            .cloned()
                            .expect_or_log(format!("form data field not exists: {}", k).as_str()),
                        FormItemKey::Custom { getter, .. } => getter(data),
                        FormItemKey::None => FormValue::Option(None),
                    };

                    return self.handle_form_item_edit(form_item, &value);
                }
                (KeyCode::Esc | KeyCode::Left, SettingsFormState::Loaded { .. }) if modifiers.is_empty() => {
                    if state.settings_form_is_changed {
                        self.is_exit_confirm_visible = true;

                        return UiAction::Consumed;
                    }

                    self.form_list_state = ListState::default();

                    return UiAction::SettingsFormCancel;
                }
                (KeyCode::Esc, SettingsFormState::Saving { id }) if modifiers.is_empty() => {
                    return UiAction::SettingsCancelFormSaving(*id);
                }
                (KeyCode::Char('r'), SettingsFormState::Loaded { .. })
                    if modifiers.is_empty() && state.settings_form_is_changed =>
                {
                    return UiAction::SettingsResetForm;
                }
                (KeyCode::Char('s'), SettingsFormState::Loaded { id, .. })
                    if modifiers.is_empty() && state.settings_form_is_changed =>
                {
                    return UiAction::SettingsSaveForm(*id);
                }
                (KeyCode::Char('c'), SettingsFormState::Loaded { id, form_items }) if modifiers.is_empty() => {
                    let index = self.form_list_state.selected.expect("should be Some");
                    let data = state.settings_form_data.as_ref().expect("should be Some");
                    let form_item = form_items[index];
                    let form_value = match form_item.key {
                        FormItemKey::Simple(k) => data.get(k).cloned(),
                        FormItemKey::Custom { getter, .. } => Some(getter(data)),
                        FormItemKey::None => None,
                    };

                    if let Some(v) = form_value {
                        return UiAction::ClipboardCopy(form_item.format(&v));
                    }
                }
                _ => {}
            },
            _ => {}
        }

        UiAction::Unhandled
    }

    fn render(&mut self, state: &State, frame: &mut Frame, area: Rect, _emit: &impl Fn(UiAction)) {
        let palette = state.theme().palette();
        let h = Layout::horizontal([Constraint::Ratio(2, 6), Constraint::Ratio(4, 6)]).split(area);

        self.settings_list_state.fix_selection(state.settings_menu.len());

        // Menu
        let menu_block = Block::bordered()
            .border_type(BorderType::Rounded)
            .padding(Padding::symmetric(1, 0));
        let menu_block = if state.settings_form_state == SettingsFormState::Inactive {
            menu_block.border_focused(&palette)
        } else {
            menu_block.border(&palette)
        };

        let menu_block_area = menu_block.inner(h[0]);

        menu_block.render(h[0], frame.buffer_mut());

        let menu_list_builder = ListBuilder::new(|context| {
            let settings_item = &state.settings_menu[context.index];

            let item = SettingsItemWidget {
                settings_item,
                is_selected: context.is_selected,
                is_highlighted: context.is_selected && state.settings_form_state != SettingsFormState::Inactive,
                is_implemented: if let SettingsItem::Form { id, .. } = settings_item {
                    FORMS.contains_key(id)
                } else {
                    true
                },
            };

            (Themed::new(item, &palette), 1)
        });

        let menu = ListView::new(menu_list_builder, state.settings_menu.len())
            .infinite_scrolling(false)
            .scrollbar(default_scrollbar(&palette))
            .add_modifier(if state.settings_form_state != SettingsFormState::Inactive {
                Modifier::DIM
            } else {
                Modifier::empty()
            });

        menu.render(menu_block_area, frame.buffer_mut(), &mut self.settings_list_state);

        // Form
        let form_block = Block::bordered()
            .border_type(BorderType::Rounded)
            .border_style(if state.settings_form_state == SettingsFormState::Inactive {
                Style::new().border(&palette)
            } else {
                Style::new().border_focused(&palette)
            })
            .padding(Padding::symmetric(1, 0));

        let form_block_area = form_block.inner(h[1]);

        match &state.settings_form_state {
            SettingsFormState::Inactive => {
                PlaceholderWidget::dark_gray("choose the setting").render(
                    form_block_area,
                    frame.buffer_mut(),
                    &palette,
                );
            }
            SettingsFormState::Loading { .. } => {
                PlaceholderWidget::dark_gray("loading...").render(form_block_area, frame.buffer_mut(), &palette);
            }
            SettingsFormState::LoadingFailed { error, .. } => {
                PlaceholderWidget::new(
                    Paragraph::new(vec![
                        Line::from(format!(" {} ", error)).error_badge(&palette),
                        Line::from(""),
                        Line::from("Try to (re)connect to the device").muted(&palette),
                    ])
                    .centered()
                    .wrap(Wrap { trim: false }),
                )
                .render(form_block_area, frame.buffer_mut(), &palette);
            }
            SettingsFormState::Loaded { form_items, .. } => {
                let data = state.settings_form_data.as_ref().expect("should be Some");
                let original_data = state.settings_form_original_data.as_ref().expect("should be Some");

                self.render_form(
                    form_items,
                    data,
                    original_data,
                    form_block_area,
                    frame.buffer_mut(),
                    &palette,
                );

                // active input popup
                if let Some(state) = self.popup_input_state.as_mut() {
                    PopupInputWidget::new(40).render(form_block_area, frame.buffer_mut(), state, &palette);
                }

                // active dropdown popup
                if let Some(state) = self.popup_dropdown_state.as_mut() {
                    PopupDropdownWidget::new(40).render(form_block_area, frame.buffer_mut(), state, &palette);
                }

                // active bitmask dropdown popup
                if let Some(state) = self.popup_dropdown_bitmask_state.as_mut() {
                    PopupDropdownBitmaskWidget::new(40).render(form_block_area, frame.buffer_mut(), state, &palette);
                }

                // action confirm popup
                if self.popup_action_confirm.is_some() {
                    PopupConfirmWidget::new("Are you sure?", "yes", "no", 28, Style::new().warning(&palette)).render(
                        form_block_area,
                        frame.buffer_mut(),
                        &palette,
                    );
                }

                // confirm popup
                if self.is_exit_confirm_visible {
                    PopupConfirmWidget::new(
                        "There are unsaved settings, do you want to reset the fields?",
                        "reset",
                        "cancel",
                        36,
                        Style::new().warning(&palette),
                    )
                    .render(form_block_area, frame.buffer_mut(), &palette);
                }
            }
            SettingsFormState::Saving { .. } => {
                PlaceholderWidget::yellow("saving...").render(form_block_area, frame.buffer_mut(), &palette);
            }
        }

        form_block.render(h[1], frame.buffer_mut());
    }
}

fn handle_popup_input_submit(form_item: &FormItem, input_state: &mut PopupInputState) -> anyhow::Result<FormValue> {
    let input_value = input_state.get_value();
    form_item.parse_input(input_value)
}

struct SettingsItemWidget<'a> {
    settings_item: &'a SettingsItem,
    is_selected: bool,
    is_highlighted: bool,
    is_implemented: bool,
}

impl ThemedWidget for SettingsItemWidget<'_> {
    fn render(self, area: Rect, buf: &mut Buffer, palette: &Palette) {
        let block = Block::new().padding(Padding::right(2));
        let block_area = block.inner(area);

        block.render(area, buf);

        match self.settings_item {
            SettingsItem::Group { title } => {
                Line::from(Span::from(*title).accent(palette).add_modifier(if self.is_selected {
                    Modifier::REVERSED
                } else {
                    Modifier::empty()
                }))
                .render(block_area, buf);
            }
            SettingsItem::Form { title, .. } => {
                let line = Line::from(vec![
                    if self.is_selected && !self.is_highlighted {
                        Span::from("█ ")
                    } else {
                        Span::from("  ")
                    },
                    Span::from(*title).add_modifier(if !self.is_implemented {
                        Modifier::DIM
                    } else {
                        Modifier::empty()
                    }),
                ]);
                let line = if self.is_selected {
                    line.border_focused(palette)
                } else {
                    line.foreground(palette)
                };

                line.add_modifier(if self.is_highlighted {
                    Modifier::REVERSED
                } else {
                    Modifier::empty()
                })
                .render(block_area, buf);
            }
        }
    }
}

struct FormItemWidget<'a> {
    form_item: &'a FormItem,
    value: FormValue,
    is_selected: bool,
    is_changed: bool,
}

impl ThemedWidget for FormItemWidget<'_> {
    fn render(self, area: Rect, buf: &mut Buffer, palette: &Palette) {
        let h = Layout::horizontal([
            Constraint::Fill(1),
            Constraint::Length(1),
            Constraint::Fill(1),
            Constraint::Length(2),
        ])
        .split(area);

        // title
        let title_span = Span::from(self.form_item.title).add_modifier(if self.is_selected {
            Modifier::UNDERLINED | Modifier::BOLD
        } else {
            Modifier::empty()
        });
        let title_span = if self.is_changed {
            title_span.changed(palette)
        } else {
            title_span.foreground(palette)
        };

        Line::from(title_span).render(h[0], buf);

        // value
        let line = match self.form_item.kind {
            FormItemKind::ReadOnly
            | FormItemKind::InputOfString
            | FormItemKind::InputOfInt32
            | FormItemKind::InputOfUnsignedInt32
            | FormItemKind::InputOfFloat32
            | FormItemKind::InputOfBase64
            | FormItemKind::BitMask(_) => {
                let formatted = self.form_item.format(&self.value);
                let is_empty = formatted.is_empty();

                Line::from(
                    Span::from(if !is_empty { formatted } else { "(empty)".to_owned() }).patch_style(
                        match (self.is_selected, self.is_changed) {
                            (true, true) => Style::new().selection_changed(palette),
                            (true, false) => Style::new().selection(palette),
                            (false, true) => Style::new().changed(palette),
                            _ if is_empty => Style::new().muted(palette),
                            _ => Style::new(),
                        },
                    ),
                )
            }
            FormItemKind::MaskedInputOfString | FormItemKind::MaskedInputOfBase64 => {
                let formatted = self.form_item.format(&self.value);
                let is_empty = formatted.is_empty();

                Line::from(
                    Span::from(if !is_empty {
                        "********".to_owned()
                    } else {
                        "(empty)".to_owned()
                    })
                    .patch_style(match (self.is_selected, self.is_changed) {
                        (true, true) => Style::new().selection_changed(palette),
                        (true, false) => Style::new().selection(palette),
                        (false, true) => Style::new().changed(palette),
                        _ if is_empty => Style::new().muted(palette),
                        _ => Style::new(),
                    }),
                )
            }
            FormItemKind::Enum(_) => {
                let formatted = format!("{} ↓", self.form_item.format(&self.value));

                Line::from(
                    Span::from(formatted).patch_style(match (self.is_selected, self.is_changed) {
                        (true, true) => Style::new().selection_changed(palette),
                        (true, false) => Style::new().selection(palette),
                        (false, true) => Style::new().changed(palette),
                        _ => Style::new(),
                    }),
                )
            }
            FormItemKind::Switch => {
                let value = match &self.value {
                    FormValue::Bool(v) => *v,
                    FormValue::Option(Some(b)) => b.as_bool(),
                    FormValue::Option(None) => false,
                    other => unreachable!("unexpected switch value: {:?}", other),
                };

                Line::from(
                    Span::from(if value { "[■]".to_owned() } else { "[_]".to_owned() }).patch_style(
                        match (self.is_selected, self.is_changed) {
                            (true, true) => Style::new().selection_changed(palette),
                            (true, false) => Style::new().selection(palette),
                            (false, true) => Style::new().changed(palette),
                            _ => Style::new(),
                        },
                    ),
                )
            }
            FormItemKind::Button(_) => {
                let formatted = self.form_item.format(&self.value);

                Line::from(
                    Span::from(formatted)
                        .primary(palette)
                        .add_modifier(if self.is_selected {
                            Modifier::REVERSED
                        } else {
                            Modifier::empty()
                        }),
                )
            }
            FormItemKind::Action(_) | FormItemKind::ActionWithConfirmation(_) => {
                let formatted = self.form_item.format(&self.value);

                Line::from(Span::from(formatted).accent(palette).add_modifier(if self.is_selected {
                    Modifier::REVERSED
                } else {
                    Modifier::empty()
                }))
            }
        };

        line.render(h[2], buf);
    }
}
