use crossterm::style::{Color, Stylize};
use rustyline::config::Configurer;
use rustyline::DefaultEditor;

pub struct TerminalUI {
    reader: DefaultEditor,
    quit: bool,
}

impl TerminalUI {
    pub fn new() -> Self {
        let mut reader = DefaultEditor::new().expect("Failed to create terminal reader");
        let _ = reader.set_max_history_size(100);
        Self {
            reader,
            quit: false,
        }
    }

    pub fn should_quit(&self) -> bool {
        self.quit
    }

    pub fn set_quit(&mut self) {
        self.quit = true;
    }

    pub fn display_welcome(&self) {
        println!();
        println!("  {}", "Sett".to_string().bold().with(Color::Cyan));
        println!(
            "  {}",
            "An open source AI coding agent"
                .with(Color::DarkGrey)
                .italic()
        );
        println!(
            "  {}",
            "Type your task or 'quit' to exit."
                .with(Color::DarkGrey)
                .italic()
        );
        println!();
    }

    pub fn read_input(&mut self, prompt: &str) -> Option<String> {
        let input = self
            .reader
            .readline(prompt)
            .map(|s| s.trim().to_string());

        match input {
            Ok(line) => {
                if line.eq_ignore_ascii_case("quit") || line.eq_ignore_ascii_case("exit") {
                    self.quit = true;
                    return None;
                }
                if !line.is_empty() {
                    let _ = self.reader.add_history_entry(line.as_str());
                }
                Some(line)
            }
            Err(_) => {
                self.quit = true;
                None
            }
        }
    }

    pub fn display_user_message(&self, message: &str) {
        println!();
        println!("  {} {}", "You".with(Color::Green).bold(), message);
    }

    pub fn display_assistant_message(&self, message: &str) {
        println!();
        for line in message.lines() {
            println!("  {}", line);
        }
        println!();
    }

    pub fn display_assistant_stream_start(&self) {
        print!("  ");
    }

    pub fn display_assistant_stream_chunk(&self, chunk: &str) {
        print!("{}", chunk.with(Color::White));
    }

    pub fn display_assistant_stream_end(&self) {
        println!();
        println!();
    }

    pub fn display_tool_call(&self, name: &str, args: &str) {
        println!(
            "  {}",
            format!("⚡ {} {}", name, args)
                .with(Color::Yellow)
                .italic()
        );
    }

    pub fn display_tool_result(&self, result: &str) {
        for line in result.lines().take(20) {
            println!("  {}", line.with(Color::DarkGrey));
        }
        if result.lines().count() > 20 {
            println!(
                "  {}",
                "... (output truncated)"
                    .with(Color::DarkGrey)
                    .italic()
            );
        }
        println!();
    }

    pub fn display_error(&self, error: &str) {
        println!(
            "  {}",
            format!("Error: {}", error)
                .with(Color::Red)
                .bold()
        );
    }

    pub fn display_info(&self, info: &str) {
        println!("  {}", info.with(Color::Cyan).italic());
    }
}
