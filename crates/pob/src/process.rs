//! The running Path of Building program.

use crate::EngineError;
use serde_json::Value;
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

/// Starting reads all game data; a slow disk needs a while.
const START: Duration = Duration::from_secs(60);
const ANSWER: Duration = Duration::from_secs(20);

pub struct Process {
    child: Child,
    input: ChildStdin,
    answers: Receiver<Value>,
}

impl Process {
    pub fn start(folder: &Path) -> Result<Self, EngineError> {
        let program = folder.join(if cfg!(windows) {
            "luajit.exe"
        } else {
            "luajit"
        });
        let scripts = folder.join("pob");
        if !program.is_file() || !scripts.join("server.lua").is_file() {
            return Err(EngineError::Missing);
        }
        let mut command = Command::new(program);
        // Relative paths only: Lua cannot open a folder with Korean letters
        // in its name, but Windows can start a program inside one.
        command
            .arg("server.lua")
            .current_dir(scripts)
            .env("LUA_PATH", "../lua/?.lua;../lua/?/init.lua;./?.lua")
            .env("LUA_CPATH", "../?.dll;../?.so")
            .env_remove("LUA_INIT")
            .env_remove("CI")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            command.creation_flags(CREATE_NO_WINDOW);
        }
        let mut child = command
            .spawn()
            .map_err(|e| EngineError::Failed(e.to_string()))?;
        let input = child.stdin.take().expect("stdin is piped");
        let output = child.stdout.take().expect("stdout is piped");
        let (send, answers) = channel();
        std::thread::spawn(move || {
            for line in BufReader::new(output).lines().map_while(Result::ok) {
                let Ok(value) = serde_json::from_str(&line) else {
                    continue;
                };
                if send.send(value).is_err() {
                    return;
                }
            }
        });
        let process = Self {
            child,
            input,
            answers,
        };
        process
            .answers
            .recv_timeout(START)
            .map_err(|_| EngineError::NoAnswer)?;
        Ok(process)
    }

    pub fn ask(&mut self, request: &Value) -> Result<Value, EngineError> {
        writeln!(self.input, "{request}").map_err(|_| EngineError::NoAnswer)?;
        let mut answer = self
            .answers
            .recv_timeout(ANSWER)
            .map_err(|_| EngineError::NoAnswer)?;
        match answer.get_mut("ok") {
            Some(ok) => Ok(ok.take()),
            None => Err(EngineError::Failed(answer["error"].to_string())),
        }
    }
}

impl Drop for Process {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
