use ratatui::{
    layout::{Alignment, Constraint, Direction, Layout, Position, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Cell, Paragraph, Row, Sparkline, Table},
    Frame,
};

use crate::app::{App, InputMode};

pub fn draw(frame: &mut Frame, app: &App) {
    let area = frame.area();

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Min(5),
            Constraint::Length(5),
            Constraint::Length(3),
        ])
        .split(area);

    draw_table(frame, app, chunks[0]);
    draw_sparkline(frame, app, chunks[1]);
    draw_help(frame, app, chunks[2]);
}

fn draw_table(frame: &mut Frame, app: &App, area: Rect) {
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(Color::DarkGray))
        .title(" pings ")
        .title_style(
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        );

    if app.hosts.is_empty() {
        let empty = Paragraph::new(vec![
            Line::from(""),
            Line::from(Span::styled(
                "No hosts configured.",
                Style::default().fg(Color::DarkGray),
            )),
            Line::from(vec![
                Span::styled("Press ", Style::default().fg(Color::DarkGray)),
                Span::styled("a", Style::default().fg(Color::Cyan)),
                Span::styled(" to add one.", Style::default().fg(Color::DarkGray)),
            ]),
        ])
        .alignment(Alignment::Center)
        .block(block);
        frame.render_widget(empty, area);
        return;
    }

    let header = Row::new(vec![
        Cell::from("  HOST"),
        Cell::from("PING"),
        Cell::from("MIN"),
        Cell::from("AVG"),
        Cell::from("MAX"),
        Cell::from("LOSS"),
    ])
    .style(
        Style::default()
            .fg(Color::Cyan)
            .add_modifier(Modifier::BOLD),
    )
    .height(1);

    let rows: Vec<Row> = app
        .hosts
        .iter()
        .enumerate()
        .map(|(i, host)| {
            let indicator = if i == app.selected { "▸ " } else { "  " };

            let status_dot = if host.stats.total_count == 0 {
                Span::styled("○ ", Style::default().fg(Color::DarkGray))
            } else if host.stats.is_up() {
                Span::styled("● ", Style::default().fg(Color::Green))
            } else {
                Span::styled("● ", Style::default().fg(Color::Red))
            };

            let name = host.display_name();
            let host_cell = Cell::from(Line::from(vec![
                Span::raw(indicator),
                status_dot,
                Span::raw(name),
            ]));

            let ping_text = format_ms(host.stats.current);
            let min_text = format_ms(host.stats.min);
            let avg_text = format_ms(host.stats.avg());
            let max_text = format_ms(host.stats.max);
            let loss_text = if host.stats.total_count > 0 {
                format!("{:.1}%", host.stats.loss_pct())
            } else {
                String::from("--")
            };

            let row_style = if i == app.selected {
                Style::default().add_modifier(Modifier::BOLD)
            } else {
                Style::default()
            };

            Row::new(vec![
                host_cell,
                Cell::from(ping_text).style(ping_color(host.stats.current)),
                Cell::from(min_text),
                Cell::from(avg_text),
                Cell::from(max_text),
                Cell::from(loss_text).style(loss_color(host.stats.loss_pct())),
            ])
            .style(row_style)
        })
        .collect();

    let widths = [
        Constraint::Min(20),
        Constraint::Length(10),
        Constraint::Length(10),
        Constraint::Length(10),
        Constraint::Length(10),
        Constraint::Length(8),
    ];

    let table = Table::new(rows, widths).header(header).block(block);

    frame.render_widget(table, area);
}

fn draw_sparkline(frame: &mut Frame, app: &App, area: Rect) {
    if app.hosts.is_empty() || app.selected >= app.hosts.len() {
        let empty = Block::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(Style::default().fg(Color::DarkGray))
            .title(" history ")
            .title_style(Style::default().fg(Color::DarkGray));
        frame.render_widget(empty, area);
        return;
    }

    let host = &app.hosts[app.selected];
    let data = host.stats.sparkline_data();

    let title = match (&host.config.ssh_user, &host.config.ssh_password) {
        (Some(user), Some(_)) => format!(" {} ({}@ + pw) ", host.config.address, user),
        (Some(user), None) => format!(" {} ({}@) ", host.config.address, user),
        _ => format!(" {} ", host.config.address),
    };

    let sparkline = Sparkline::default()
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_type(BorderType::Rounded)
                .border_style(Style::default().fg(Color::DarkGray))
                .title(title)
                .title_style(Style::default().fg(Color::White)),
        )
        .data(&data)
        .style(Style::default().fg(Color::Cyan));

    frame.render_widget(sparkline, area);
}

fn draw_help(frame: &mut Frame, app: &App, area: Rect) {
    match app.mode {
        InputMode::Normal => {
            let help = Line::from(vec![
                Span::styled(" [a]", Style::default().fg(Color::Cyan)),
                Span::styled(" Add  ", Style::default().fg(Color::DarkGray)),
                Span::styled("[d]", Style::default().fg(Color::Cyan)),
                Span::styled(" Delete  ", Style::default().fg(Color::DarkGray)),
                Span::styled("[s]", Style::default().fg(Color::Cyan)),
                Span::styled(" SSH  ", Style::default().fg(Color::DarkGray)),
                Span::styled("[u]", Style::default().fg(Color::Cyan)),
                Span::styled(" User  ", Style::default().fg(Color::DarkGray)),
                Span::styled("[p]", Style::default().fg(Color::Cyan)),
                Span::styled(" Password  ", Style::default().fg(Color::DarkGray)),
                Span::styled("[", Style::default().fg(Color::Cyan)),
                Span::styled("\u{2191}\u{2193}", Style::default().fg(Color::Cyan)),
                Span::styled("]", Style::default().fg(Color::Cyan)),
                Span::styled(" Navigate  ", Style::default().fg(Color::DarkGray)),
                Span::styled("[q]", Style::default().fg(Color::Cyan)),
                Span::styled(" Quit", Style::default().fg(Color::DarkGray)),
            ]);

            let paragraph = Paragraph::new(help).block(
                Block::default()
                    .borders(Borders::ALL)
                    .border_type(BorderType::Rounded)
                    .border_style(Style::default().fg(Color::DarkGray)),
            );
            frame.render_widget(paragraph, area);
        }
        InputMode::AddingHost => {
            draw_input(frame, app, area, "Add host (user@address label)", false);
        }
        InputMode::SettingSshUser => {
            let label = if !app.hosts.is_empty() && app.selected < app.hosts.len() {
                format!("SSH user for {}", app.hosts[app.selected].config.address)
            } else {
                "SSH user".to_string()
            };
            draw_input(frame, app, area, &label, false);
        }
        InputMode::SettingSshPassword => {
            let label = if !app.hosts.is_empty() && app.selected < app.hosts.len() {
                format!("SSH password for {}", app.hosts[app.selected].config.address)
            } else {
                "SSH password".to_string()
            };
            draw_input(frame, app, area, &label, true);
        }
    }
}

fn draw_input(frame: &mut Frame, app: &App, area: Rect, label: &str, masked: bool) {
    let prefix = format!("{}: ", label);
    let display_text = if masked {
        "*".repeat(app.input.len())
    } else {
        app.input.clone()
    };

    let input = Paragraph::new(Line::from(vec![
        Span::styled(&prefix, Style::default().fg(Color::Yellow)),
        Span::raw(&display_text),
    ]))
    .block(
        Block::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(Style::default().fg(Color::Yellow))
            .title(" Enter \u{23CE}  Esc \u{2715} ")
            .title_style(Style::default().fg(Color::DarkGray)),
    );
    frame.render_widget(input, area);

    let cursor_x = area.x + 1 + prefix.len() as u16 + app.cursor as u16;
    let cursor_y = area.y + 1;
    frame.set_cursor_position(Position::new(cursor_x, cursor_y));
}

fn format_ms(ms: Option<f64>) -> String {
    match ms {
        Some(v) if v < 1.0 => format!("{:.2}ms", v),
        Some(v) if v < 10.0 => format!("{:.1}ms", v),
        Some(v) => format!("{:.0}ms", v),
        None => String::from("--"),
    }
}

fn ping_color(ms: Option<f64>) -> Style {
    match ms {
        Some(v) if v < 20.0 => Style::default().fg(Color::Green),
        Some(v) if v < 100.0 => Style::default().fg(Color::Yellow),
        Some(v) if v < 500.0 => Style::default().fg(Color::Rgb(255, 165, 0)),
        Some(_) => Style::default().fg(Color::Red),
        None => Style::default().fg(Color::DarkGray),
    }
}

fn loss_color(pct: f64) -> Style {
    if pct <= 0.0 {
        Style::default().fg(Color::Green)
    } else if pct < 10.0 {
        Style::default().fg(Color::Yellow)
    } else {
        Style::default().fg(Color::Red)
    }
}
