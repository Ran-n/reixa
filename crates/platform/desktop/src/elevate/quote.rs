/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/10 08:19:51.587497
+ Revised: 	2026/12/23 21:48:06.454288
*/

//! The command line for an elevated run: each argument quoted so that Windows' parser reads it back
//! unchanged, which is what a path with spaces needs.

/// The arguments as one command line, each quoted by [`quote_argument`].
pub fn join_arguments(arguments: &[String]) -> String {
    arguments.iter().map(|argument| quote_argument(argument)).collect::<Vec<_>>().join(" ")
}

/// One argument, quoted so that it reads back unchanged: spaces, tabs and quotes are escaped, and
/// backslashes before a quote are doubled.
pub fn quote_argument(argument: &str) -> String {
    if !argument.is_empty() && !argument.contains([' ', '\t', '"']) {
        return argument.to_owned();
    }
    let mut quoted = String::from('"');
    let mut backslashes = 0;
    for ch in argument.chars() {
        match ch {
            '\\' => backslashes += 1,
            '"' => {
                quoted.extend(std::iter::repeat_n('\\', backslashes * 2 + 1));
                quoted.push('"');
                backslashes = 0;
            }
            _ => {
                quoted.extend(std::iter::repeat_n('\\', backslashes));
                quoted.push(ch);
                backslashes = 0;
            }
        }
    }
    quoted.extend(std::iter::repeat_n('\\', backslashes * 2));
    quoted.push('"');
    quoted
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Splits a command line the way Windows' argument parser does (the rules `quote_argument` follows).
    fn split(line: &str) -> Vec<String> {
        let mut parser = Splitter {
            chars: line.chars().peekable(),
            args: Vec::new(),
            current: String::new(),
            quoted: false,
            started: false,
        };
        while let Some(ch) = parser.chars.next() {
            parser.step(ch);
        }
        if parser.started {
            parser.args.push(parser.current);
        }
        parser.args
    }

    struct Splitter<'a> {
        chars: std::iter::Peekable<std::str::Chars<'a>>,
        args: Vec<String>,
        current: String,
        quoted: bool,
        started: bool,
    }

    impl Splitter<'_> {
        fn step(&mut self, ch: char) {
            match ch {
                '\\' => self.backslashes(),
                '"' => {
                    self.quoted = !self.quoted;
                    self.started = true;
                }
                ' ' if !self.quoted => self.end_word(),
                _ => {
                    self.current.push(ch);
                    self.started = true;
                }
            }
        }

        /// A run of backslashes: literal, unless it precedes a quote (then half, and an odd one escapes it).
        fn backslashes(&mut self) {
            let mut run = 1;
            while self.chars.next_if_eq(&'\\').is_some() {
                run += 1;
            }
            self.started = true;
            if self.chars.peek() != Some(&'"') {
                self.current.extend(std::iter::repeat_n('\\', run));
                return;
            }
            self.current.extend(std::iter::repeat_n('\\', run / 2));
            if run % 2 == 1 {
                self.chars.next();
                self.current.push('"');
            }
        }

        fn end_word(&mut self) {
            if self.started {
                self.args.push(std::mem::take(&mut self.current));
                self.started = false;
            }
        }
    }

    fn round_trip(arguments: &[&str]) -> Vec<String> {
        let owned: Vec<String> = arguments.iter().map(|a| (*a).to_owned()).collect();
        split(&join_arguments(&owned))
    }

    #[test]
    fn plain_arguments_are_not_quoted() {
        assert_eq!(quote_argument("--replace-installed"), "--replace-installed");
    }

    #[test]
    fn a_path_with_spaces_comes_back_whole() {
        let path = r"C:\Program Files\reixa\reixa.exe";
        assert_eq!(quote_argument(path), format!("\"{path}\""));
        assert_eq!(round_trip(&[path, "download"]), [path, "download"]);
    }

    #[test]
    fn quotes_backslashes_and_empty_arguments_round_trip() {
        let tricky = [r#"a "quoted" word"#, r"trailing\", r"C:\my dir\", "", "tab\tin", r"back\\slash"];
        assert_eq!(round_trip(&tricky), tricky);
    }
}
