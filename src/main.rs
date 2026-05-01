use clap::{Parser, Subcommand};
use crossterm::{
    event::{self, Event, KeyCode},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use morphica::{render_dashboard, render_receipt, sample_case, DecisionCase};
use ratatui::{
    backend::CrosstermBackend,
    layout::{Constraint, Direction, Layout},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Paragraph},
    Terminal,
};
use std::{
    fs,
    io::{self, IsTerminal},
    path::PathBuf,
    time::Duration,
};

#[derive(Parser)]
#[command(name = "morphica")]
#[command(about = "Rust TUI for morphological analysis decision option-space mapping")]
#[command(version)]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    /// Print a starter decision case as JSON
    Sample,
    /// Analyze a decision case JSON file and print a TUI-friendly report
    Analyze {
        /// JSON file to analyze, or omit with --sample
        #[arg(short, long)]
        input: Option<PathBuf>,
        /// Analyze the built-in sample case
        #[arg(long)]
        sample: bool,
        /// Output JSON instead of a text dashboard
        #[arg(long)]
        json: bool,
        /// Number of plausible paths to show
        #[arg(short, long, default_value_t = 5)]
        limit: usize,
    },
    /// Launch the terminal interface, or print a non-TTY fallback dashboard in CI
    Tui {
        #[arg(short, long)]
        input: Option<PathBuf>,
        #[arg(long)]
        sample: bool,
    },
    /// Export an option-space receipt for a path id
    Receipt {
        #[arg(short, long)]
        input: Option<PathBuf>,
        #[arg(long)]
        sample: bool,
        #[arg(long, default_value_t = 1)]
        path: usize,
    },
}

fn main() {
    if let Err(err) = run() {
        eprintln!("morphica: {err}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let cli = Cli::parse();
    match cli.command.unwrap_or(Command::Tui {
        input: None,
        sample: true,
    }) {
        Command::Sample => {
            println!(
                "{}",
                serde_json::to_string_pretty(&sample_case()).map_err(|e| e.to_string())?
            );
        }
        Command::Analyze {
            input,
            sample,
            json,
            limit,
        } => {
            let case = load_case(input, sample)?;
            let report = case.analyze()?;
            if json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&report).map_err(|e| e.to_string())?
                );
            } else {
                print!("{}", render_dashboard(&report, limit));
            }
        }
        Command::Tui { input, sample } => {
            let case = load_case(input, sample)?;
            let report = case.analyze()?;
            if io::stdin().is_terminal() && io::stdout().is_terminal() {
                launch_tui(&case, &report).map_err(|e| e.to_string())?;
            } else {
                print!("{}", render_dashboard(&report, 6));
            }
        }
        Command::Receipt {
            input,
            sample,
            path,
        } => {
            let case = load_case(input, sample)?;
            let report = case.analyze()?;
            println!("{}", render_receipt(&case, &report, path)?);
        }
    }
    Ok(())
}

fn load_case(input: Option<PathBuf>, use_sample: bool) -> Result<DecisionCase, String> {
    if use_sample || input.is_none() {
        return Ok(sample_case());
    }
    let path = input.unwrap();
    let text =
        fs::read_to_string(&path).map_err(|e| format!("failed to read {}: {e}", path.display()))?;
    serde_json::from_str(&text)
        .map_err(|e| format!("invalid decision JSON in {}: {e}", path.display()))
}

fn launch_tui(case: &DecisionCase, report: &morphica::AnalysisReport) -> io::Result<()> {
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;
    let result = loop {
        terminal.draw(|f| {
            let area = f.size();
            let chunks = Layout::default()
                .direction(Direction::Vertical)
                .margin(1)
                .constraints([Constraint::Length(5), Constraint::Min(8), Constraint::Length(3)])
                .split(area);
            let title = Paragraph::new(vec![
                Line::from(vec![Span::styled("Morphica", Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)), Span::raw(format!(" — {}", case.title))]),
                Line::from(format!("{} raw paths | {} viable | {} tension | {} impossible | {} dominated", report.raw_combination_count, report.viable_count, report.tension_count, report.impossible_count, report.dominated_count)),
            ]).block(Block::default().borders(Borders::ALL).title("Decision field"));
            f.render_widget(title, chunks[0]);

            let body = render_dashboard(report, 8);
            let paragraph = Paragraph::new(body).block(Block::default().borders(Borders::ALL).title("Plausible islands"));
            f.render_widget(paragraph, chunks[1]);

            let footer = Paragraph::new("Press q or Esc to quit. Use `morphica receipt --sample --path <id>` to export a decision receipt.")
                .style(Style::default().fg(Color::Gray))
                .block(Block::default().borders(Borders::ALL));
            f.render_widget(footer, chunks[2]);
        })?;
        if event::poll(Duration::from_millis(250))? {
            if let Event::Key(key) = event::read()? {
                if matches!(key.code, KeyCode::Char('q') | KeyCode::Esc) {
                    break Ok(());
                }
            }
        }
    };
    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    terminal.show_cursor()?;
    result
}
