//! Not an agent. It knows one goal by heart, to prove the harness works end to end.

use std::path::PathBuf;

#[derive(serde::Deserialize)]
struct Request {
    goal: String,
    workspace: PathBuf,
}

fn main() -> anyhow::Result<()> {
    let request: Request = serde_json::from_reader(std::io::stdin())?;
    if request
        .goal
        .starts_with("Create a text file called hello.txt")
    {
        std::fs::write(request.workspace.join("hello.txt"), "hello world\r\n")?;
        return Ok(());
    }
    anyhow::bail!("the stub agent does not know this goal")
}
