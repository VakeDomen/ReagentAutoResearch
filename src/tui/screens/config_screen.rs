use ratatui::{
    buffer::Buffer,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Style},
    text::Line,
    widgets::{Block, Borders, Paragraph, Widget},
};
use crate::config::AppConfig;
use crate::tui::widgets::input_field::InputField;

pub struct ConfigScreen {
    pub config: AppConfig,
    pub fields: Vec<ConfigField>,
    pub selected_field: usize,
    pub editing: bool,
}

pub struct ConfigField {
    pub name: String,
    pub value: String,
    pub placeholder: String,
}

impl ConfigScreen {
    pub fn new(config: AppConfig) -> Self {
        let fields = vec![
            ConfigField {
                name: "Provider".to_string(),
                value: config.llm.provider.clone(),
                placeholder: "openai | ollama".to_string(),
            },
            ConfigField {
                name: "Base URL".to_string(),
                value: config.llm.base_url.clone(),
                placeholder: "https://api.openai.com/v1".to_string(),
            },
            ConfigField {
                name: "API Key".to_string(),
                value: config.llm.api_key.clone(),
                placeholder: "sk-...".to_string(),
            },
            ConfigField {
                name: "Model".to_string(),
                value: config.llm.model.clone(),
                placeholder: "gpt-4o".to_string(),
            },
            ConfigField {
                name: "Temperature".to_string(),
                value: config.llm.sampling.temperature.to_string(),
                placeholder: "0.7".to_string(),
            },
            ConfigField {
                name: "Max Tokens".to_string(),
                value: config.llm.sampling.max_tokens.to_string(),
                placeholder: "4096".to_string(),
            },
        ];
        Self {
            config,
            fields,
            selected_field: 0,
            editing: false,
        }
    }

    pub fn previous(&mut self) {
        self.selected_field = self.selected_field.saturating_sub(1);
    }

    pub fn next(&mut self) {
        if self.selected_field < self.fields.len().saturating_sub(1) {
            self.selected_field += 1;
        }
    }

    pub fn toggle_edit(&mut self) {
        self.editing = !self.editing;
    }

    pub fn insert_char(&mut self, c: char) {
        if self.editing {
            self.fields[self.selected_field].value.push(c);
        }
    }

    pub fn delete_char(&mut self) {
        if self.editing {
            self.fields[self.selected_field].value.pop();
        }
    }

    pub fn apply_config(&mut self) {
        self.config.llm.provider = self.fields[0].value.clone();
        self.config.llm.base_url = self.fields[1].value.clone();
        self.config.llm.api_key = self.fields[2].value.clone();
        self.config.llm.model = self.fields[3].value.clone();
        if let Ok(temp) = self.fields[4].value.parse::<f64>() {
            self.config.llm.sampling.temperature = temp;
        }
        if let Ok(tokens) = self.fields[5].value.parse::<u32>() {
            self.config.llm.sampling.max_tokens = tokens;
        }
        self.config.save();
    }
}

impl Widget for &ConfigScreen {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(3),
                Constraint::Min(1),
                Constraint::Length(3),
            ])
            .split(area);

        let title = Paragraph::new(Line::from(" LLM Configuration "))
            .style(Style::default().fg(Color::Yellow).bg(Color::Rgb(30, 30, 40)))
            .block(Block::default().borders(Borders::ALL).border_style(Style::default().fg(Color::Yellow)));
        title.render(chunks[0], buf);

        let field_area = chunks[1];
        let field_chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints(vec![Constraint::Length(3); self.fields.len()])
            .split(field_area);

        for (i, field) in self.fields.iter().enumerate() {
            if i < field_chunks.len() {
                let input = InputField {
                    value: &field.value,
                    placeholder: &field.placeholder,
                    cursor_position: field.value.len(),
                    title: &field.name,
                    focused: self.editing && self.selected_field == i,
                };
                input.render(field_chunks[i], buf);
            }
        }

        let footer = Paragraph::new(Line::from(
            " ↑/↓ Navigate  |  Enter Toggle Edit  |  Esc Back  |  Ctrl+S Save",
        ))
        .style(Style::default().fg(Color::DarkGray))
        .block(Block::default().borders(Borders::ALL));
        footer.render(chunks[2], buf);
    }
}
