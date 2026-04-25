use crossterm::cursor::MoveTo;
use crossterm::event::{Event, KeyCode, KeyEventKind};
use crossterm::style::{Color, Print, SetForegroundColor};
use crossterm::terminal::{
    Clear, ClearType, EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode,
};
use crossterm::{cursor, event, execute, queue, terminal};
use rand::random_range;
use std::collections::VecDeque;
use std::error::Error;
use std::io::Write;
use std::io::stdout;
use std::thread::sleep;
use std::time::{Duration, Instant};

type GameCoords = (u16, u16);

#[derive(Debug, Clone, Copy)]
enum Direction {
    Up,
    Down,
    Left,
    Right,
}

#[repr(u16)]
#[derive(Debug, Clone, Copy)]
enum GameStatus {
    Pause = 11,
    Play = 12,
    Retry = 13,
    Quit = 14,
    GameOver = 0,
}

impl TryFrom<u16> for GameStatus {
    type Error = Box<dyn Error>;
    fn try_from(value: u16) -> Result<Self, Self::Error> {
        match value {
            11 => Ok(GameStatus::Pause),
            12 => Ok(GameStatus::Play),
            13 => Ok(GameStatus::Retry),
            14 => Ok(GameStatus::Quit),
            _ => Err("Invalid Game Status".into()),
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum BulletStatus {
    Active,
    Collided,
    ReadyForDrop,
}

#[derive(Clone, Copy)]
struct Bullet {
    position: GameCoords,
    direction: Direction,
    status: BulletStatus,
}

impl Bullet {
    fn new(position: GameCoords, direction: Direction) -> Self {
        Self {
            position,
            direction,
            status: BulletStatus::Active,
        }
    }
}

struct Game {
    snake: VecDeque<GameCoords>,
    snake_direction: Direction,
    apple: GameCoords,
    score: u32,
    bounds: GameCoords,
    game_status: GameStatus,
    arrow: GameCoords,
    bullets: Vec<Bullet>,
}

impl Game {
    fn new(bounds: GameCoords) -> Self {
        let mut snake = VecDeque::new();
        snake.push_back((bounds.0 / 2, bounds.1 / 2));
        snake.push_back((bounds.0 / 2 - 1, bounds.1 / 2));
        snake.push_back((bounds.0 / 2 - 2, bounds.1 / 2));
        let mut game = Self {
            snake,
            bounds,
            score: 0u32,
            apple: (0, 0),
            snake_direction: Direction::Right,
            game_status: GameStatus::Pause,
            arrow: (20, 11),
            bullets: vec![],
        };
        game.spawn_apple();
        game
    }

    fn spawn_bullet(&mut self) {
        if self.bullets.len() >= 2 || self.snake.len() <= 2 {
            return;
        }
        self.snake.pop_back();
        let snake_head = self.snake[0];
        let bullet_coords: GameCoords = match self.snake_direction {
            Direction::Up => (snake_head.0, snake_head.1 - 1),
            Direction::Down => (snake_head.0, snake_head.1 + 1),
            Direction::Left => (snake_head.0 - 1, snake_head.1),
            Direction::Right => (snake_head.0 + 1, snake_head.1),
        };
        let any_match: bool = self.bullets.iter().any(|b| b.position == bullet_coords);
        if any_match {
            return;
        }
        self.bullets
            .push(Bullet::new(bullet_coords, self.snake_direction));
    }

    fn spawn_apple(&mut self) {
        loop {
            let x = random_range(1..self.bounds.0 - 1);
            let y = random_range(1..self.bounds.1 - 1);
            if !self.snake.contains(&(x, y)) {
                self.apple = (x, y);
                break;
            }
        }
    }

    fn change_snake_dir(&mut self, new_dir: Direction) {
        match (&self.snake_direction, &new_dir) {
            (Direction::Up, Direction::Down) => {}
            (Direction::Down, Direction::Up) => {}
            (Direction::Left, Direction::Right) => {}
            (Direction::Right, Direction::Left) => {}
            _ => {
                self.snake_direction = new_dir;
            }
        }
    }

    fn change_option(&mut self, direction: Direction) {
        if let GameStatus::Play = self.game_status {
            return;
        }

        let _y = match direction {
            Direction::Up => self.arrow.1 - 1,
            Direction::Down => self.arrow.1 + 1,
            _ => self.arrow.1,
        };

        self.arrow.1 = if _y >= GameStatus::Play as u16 && _y <= GameStatus::Quit as u16 {
            _y
        } else {
            self.arrow.1
        };
    }

    fn update(&mut self) {
        if let GameStatus::GameOver = self.game_status {
            return;
        } else if let GameStatus::Pause = self.game_status {
            return;
        }

        let (h_x, h_y) = self.snake[0];
        let new_h = match self.snake_direction {
            Direction::Up => (h_x, h_y - 1),
            Direction::Down => (h_x, h_y + 1),
            Direction::Left => (h_x - 1, h_y),
            Direction::Right => (h_x + 1, h_y),
        };

        // Update bullets
        for bullet in &mut self.bullets {
            if bullet.status == BulletStatus::Collided {
                continue;
            }
            let new_pos: GameCoords = match bullet.direction {
                Direction::Up => (bullet.position.0, bullet.position.1 - 1),
                Direction::Down => (bullet.position.0, bullet.position.1 + 1),
                Direction::Left => (bullet.position.0 - 1, bullet.position.1),
                Direction::Right => (bullet.position.0 + 1, bullet.position.1),
            };

            bullet.position = new_pos;
        }

        self.bullets = self
            .bullets
            .iter()
            .filter(|b| {
                b.status != BulletStatus::ReadyForDrop
                    && b.position.0 > 0
                    && b.position.0 < self.bounds.0 - 1
                    && b.position.1 > 0
                    && b.position.1 < self.bounds.1 - 1
            })
            .copied()
            .collect();

        if new_h.0 == 0
            || new_h.0 >= self.bounds.0 - 1
            || new_h.1 == 0
            || new_h.1 >= self.bounds.1 - 1
            || self.snake.contains(&new_h)
        {
            self.game_status = GameStatus::GameOver;
            return;
        }

        for bullet in self.bullets.iter_mut() {
            let pos = bullet.position;
            for part in self.snake.iter() {
                if pos == *part {
                    bullet.status = BulletStatus::Collided;
                    self.game_status = GameStatus::GameOver;
                    return;
                }
            }
        }

        self.snake.push_front(new_h);

        if self.snake[0] == self.apple {
            self.spawn_apple();
            self.score += 5;
            return;
        } else if self.bullets.iter_mut().any(|b| {
            if b.position == self.apple {
                b.status = BulletStatus::Collided;
                true
            } else {
                false
            }
        }) {
            self.score += 2;
            self.spawn_apple();
        }
        self.snake.pop_back();
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    let mut out = stdout();
    enable_raw_mode()?;
    execute!(out, EnterAlternateScreen, cursor::Hide)?;
    let (t_width, t_height) = terminal::size()?;
    if t_width < 80 || t_height < 24 {
        return Err("Terminal size is too small".into());
    }
    let mut game: Game = Game::new((t_width, t_height));
    let mut last_tick = Instant::now();
    let tick_rate = Duration::from_millis(100);
    loop {
        let timeout = tick_rate.saturating_sub(last_tick.elapsed());
        if event::poll(timeout)?
            && let Event::Key(key) = event::read()?
            && key.kind == KeyEventKind::Press
        {
            match key.code {
                KeyCode::Char('q') | KeyCode::Esc => break,
                KeyCode::Up => match game.game_status {
                    GameStatus::Pause | GameStatus::GameOver => {
                        game.change_option(Direction::Up);
                    }
                    GameStatus::Play => {
                        game.change_snake_dir(Direction::Up);
                    }
                    _ => {}
                },
                KeyCode::Down => match game.game_status {
                    GameStatus::Pause | GameStatus::GameOver => {
                        game.change_option(Direction::Down);
                    }
                    GameStatus::Play => {
                        game.change_snake_dir(Direction::Down);
                    }
                    _ => {}
                },
                KeyCode::Left => {
                    game.change_snake_dir(Direction::Left);
                }
                KeyCode::Right => {
                    game.change_snake_dir(Direction::Right);
                }
                KeyCode::Char(' ') => {
                    if let GameStatus::Play = game.game_status {
                        game.game_status = GameStatus::Pause;
                    }
                }
                KeyCode::Enter => {
                    let new_status: GameStatus = GameStatus::try_from(game.arrow.1)?;
                    match (&game.game_status, &new_status) {
                        (GameStatus::GameOver, GameStatus::Play) => {}
                        (GameStatus::Play, _) => {}
                        (_, GameStatus::Retry) => {
                            game = Game::new((t_width, t_height));
                            game.game_status = GameStatus::Play;
                        }
                        (_, _) => {
                            game.game_status = new_status;
                        }
                    }
                }
                KeyCode::Char('x') | KeyCode::Char('X') => {
                    game.spawn_bullet();
                }
                _ => {}
            }
        }

        if last_tick.elapsed() >= tick_rate {
            last_tick = Instant::now();
            game.update();
            render(&mut out, &mut game)?;
        }

        if let GameStatus::GameOver = game.game_status {
            execute!(
                out,
                SetForegroundColor(Color::Yellow),
                MoveTo(9, GameStatus::Quit as u16 + 1),
                Print(format!("G4M3 OVER FINAL SCORE: {}", game.score))
            )?;
        } else if let GameStatus::Quit = game.game_status {
            execute!(
                out,
                SetForegroundColor(Color::Yellow),
                MoveTo(9, GameStatus::Quit as u16 + 1),
                Print(format!("G4M3 OVER FINAL SCORE:->{}.BYE ;)", game.score))
            )?;
            sleep(Duration::from_secs(2));
            break;
        }
    }
    execute!(out, LeaveAlternateScreen, cursor::Show)?;
    disable_raw_mode()?;
    Ok(())
}

fn render(out: &mut impl Write, game: &mut Game) -> Result<(), Box<dyn Error>> {
    let game_score_text: String = format!("Score:->{}", game.score);

    let snake_text: String = format!("Snake Length:->{}", game.snake.len());

    let bullets_text: String = format!("Bullets:->{}", 2usize - game.bullets.len());

    let s_x = (game.bounds.0 / 2)
        .checked_sub(snake_text.len() as u16 / 2)
        .unwrap_or(game_score_text.len() as u16 + 2);
    let snake_text_coords: GameCoords = (s_x, 0);

    let arrow_points_to: GameStatus = GameStatus::try_from(game.arrow.1)?;

    queue!(out, Clear(ClearType::All))?;
    queue!(out, SetForegroundColor(Color::Cyan))?;
    for y in 0..game.bounds.1 {
        queue!(
            out,
            MoveTo(game.bounds.0, y),
            Print('#'),
            MoveTo(0, y),
            Print('#')
        )?;
    }
    for x in 0..game.bounds.0 {
        queue!(
            out,
            MoveTo(x, game.bounds.1),
            Print('#'),
            MoveTo(x, 0),
            Print('#')
        )?;
    }
    queue!(
        out,
        SetForegroundColor(Color::Green),
        MoveTo(0, 0),
        Print(game_score_text)
    )?;
    queue!(
        out,
        SetForegroundColor(Color::Red),
        MoveTo(snake_text_coords.0, snake_text_coords.1),
        Print(snake_text)
    )?;

    match game.game_status {
        GameStatus::Play => {
            // Draw snake
            for (i, part) in game.snake.iter().enumerate() {
                if i == 0 {
                    let game_char: char = match game.snake_direction {
                        Direction::Up | Direction::Down => 'S',
                        Direction::Left => 'C',
                        Direction::Right => 'D',
                    };
                    queue!(
                        out,
                        SetForegroundColor(Color::DarkMagenta),
                        MoveTo(part.0, part.1),
                        Print(game_char)
                    )?;
                } else {
                    queue!(
                        out,
                        SetForegroundColor(Color::Red),
                        MoveTo(part.0, part.1),
                        Print('o'),
                    )?;
                }
            }

            // Draw apple
            queue!(
                out,
                SetForegroundColor(Color::Green),
                MoveTo(game.apple.0, game.apple.1),
                Print('X')
            )?;

            // Draw bullets
            for bullet in &mut game.bullets {
                match bullet.status {
                    BulletStatus::Active => {
                        queue!(
                            out,
                            SetForegroundColor(Color::Yellow),
                            MoveTo(bullet.position.0, bullet.position.1),
                            Print('o')
                        )?;
                    }
                    BulletStatus::Collided => {
                        queue!(
                            out,
                            SetForegroundColor(Color::Red),
                            MoveTo(bullet.position.0, bullet.position.1),
                            Print('#')
                        )?;
                        bullet.status = BulletStatus::ReadyForDrop;
                    }
                    _ => {}
                }
            }

            queue!(out, MoveTo(10, game.bounds.1), Print(bullets_text))?;
        }
        GameStatus::GameOver | GameStatus::Pause | GameStatus::Quit => {
            queue!(out, SetForegroundColor(Color::Green))?;
            queue!(
                out,
                MoveTo(3, 2),
                Print("*****  **   **   ***   **   ** *******"),
                MoveTo(2, 3),
                Print("**   ** ***  **  ** **  **  **  **"),
                MoveTo(2, 4),
                Print("**      ** * ** **   ** ** **   **"),
                MoveTo(3, 5),
                Print("*****  **  *** ******* ****    *****"),
                MoveTo(7, 6),
                Print("** **   ** **   ** ** **   **"),
                MoveTo(2, 7),
                Print("**   ** **   ** **   ** **  **  **"),
                MoveTo(3, 8),
                Print("*****  **   ** **   ** **   ** *******")
            )?;

            queue!(
                out,
                SetForegroundColor(Color::Red),
                MoveTo(43, 2),
                Print("$$$$$    $$$   $$   $$ $$$$$$$"),
                MoveTo(42, 3),
                Print("$$   $$  $$ $$  $$$ $$$ $$"),
                MoveTo(42, 4),
                Print("$$      $$   $$ $$ $ $$ $$"),
                MoveTo(42, 5),
                Print("$$ $$$$ $$$$$$$ $$ $ $$ $$$$$"),
                MoveTo(42, 6),
                Print("$$   $$ $$   $$ $$   $$ $$"),
                MoveTo(42, 7),
                Print("$$   $$ $$   $$ $$   $$ $$"),
                MoveTo(43, 8),
                Print("$$$$$  $$   $$ $$   $$ $$$$$$$")
            )?;

            queue!(out, SetForegroundColor(Color::Yellow))?;
            queue!(out, MoveTo(3, 10), Print("[CHOOSE AN OPTION]"))?;
            queue!(
                out,
                SetForegroundColor(Color::AnsiValue(14)),
                MoveTo(12, GameStatus::Pause as u16),
                Print("[PAUSED]")
            )?;
            queue!(
                out,
                if let GameStatus::Play = arrow_points_to {
                    SetForegroundColor(Color::Yellow)
                } else {
                    SetForegroundColor(Color::AnsiValue(8))
                },
                MoveTo(9, GameStatus::Play as u16),
                Print("[PLAY GAME]")
            )?;
            queue!(
                out,
                if let GameStatus::Retry = arrow_points_to {
                    SetForegroundColor(Color::Yellow)
                } else {
                    SetForegroundColor(Color::AnsiValue(8))
                },
                MoveTo(13, GameStatus::Retry as u16),
                Print("[RETRY]")
            )?;
            queue!(
                out,
                if let GameStatus::Quit = arrow_points_to {
                    SetForegroundColor(Color::Yellow)
                } else {
                    SetForegroundColor(Color::AnsiValue(8))
                },
                MoveTo(9, GameStatus::Quit as u16),
                Print("[QUIT GAME]")
            )?;
            queue!(
                out,
                if let GameStatus::Pause = arrow_points_to {
                    SetForegroundColor(Color::AnsiValue(14))
                } else {
                    SetForegroundColor(Color::Yellow)
                },
                MoveTo(game.arrow.0, game.arrow.1),
                Print("<--")
            )?;
        }
        _ => {}
    }

    queue!(
        out,
        SetForegroundColor(Color::Yellow),
        MoveTo(0, game.bounds.1),
        Print("@tafoya"),
    )?;

    out.flush()?;
    Ok(())
}
