//! An app's own official server for assistants (MCP over HTTP). We use only
//! what `kind` lets through: a server that offers more changes nothing.

use serde_json::{Value, json};

use super::wire::{Ask, Reply, Wire};

const VERSION: &str = "2025-06-18";
/// Most tools shown to a brain, and most letters of what one says.
const TOOLS: usize = 40;
pub const LETTERS: usize = 12_000;

/// What a step does, decided here and never by a brain or a server.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Reads,
    /// Only the user sees it.
    Changes,
    /// Others see it: it waits for the user.
    Tells,
    Never,
}

/// The kind of a tool, from its name. What we do not know is never.
pub fn kind(app: &str, tool: &str) -> Kind {
    // "createJiraIssue" is three words.
    let mut apart = String::with_capacity(tool.len() + 8);
    let mut before = ' ';
    for c in tool.chars() {
        if c.is_ascii_uppercase() && before.is_ascii_lowercase() {
            apart.push('_');
        }
        apart.push(c);
        before = c;
    }
    let small = apart.to_lowercase();
    let words: Vec<&str> = small
        .split(['_', '-', '.', ' ', '/'])
        .filter(|word| !word.is_empty())
        .collect();
    let has = |any: &[&str]| words.iter().any(|word| any.contains(word));
    if has(&[
        "delete",
        "remove",
        "trash",
        "archive",
        "destroy",
        "merge",
        "close",
        "transfer",
        "invite",
        "share",
        "publish",
        "push",
        "run",
        "deploy",
        "pay",
        "fork",
        "admin",
        "member",
        "members",
        "permission",
        "permissions",
        "secret",
        "secrets",
        "key",
        "keys",
        "token",
        "webhook",
        "dismiss",
        "lock",
        "move",
        "duplicate",
        "rerun",
        "cancel",
        "enable",
        "disable",
        "execute",
        "copilot",
        "star",
        "unstar",
        "charge",
        "refund",
        "purchase",
        "buy",
        "order",
        "payment",
        "payout",
        "payouts",
        "subscribe",
        "unsubscribe",
        "ban",
        "block",
        "cancellation",
        "void",
        "approve",
        "reject",
        "sql",
        "migration",
        "migrations",
        "eval",
        "reset",
        "restore",
        "revoke",
        "grant",
        "launch",
        "unpublish",
        "clear",
        "purge",
        "drop",
        "kill",
        "terminate",
        "book",
    ]) {
        return Kind::Never;
    }
    // Zapier's own tools change what it may do, or run anything by a name
    // we do not see. Only the single actions the user picked are used.
    if app == "zapier"
        && has(&[
            "zapier",
            "workflow",
            "workflows",
            "code",
            "provision",
            "configuration",
            "feedback",
            "skill",
            "skills",
            "raw",
            "request",
            "api",
            "beta",
        ])
    {
        return Kind::Never;
    }
    let others_see = has(&[
        "comment", "comments", "reply", "review", "message", "send", "post",
    ]);
    // Words that make or change something. Outside Notion each waits.
    const MAKES: [&str; 40] = [
        "create",
        "creates",
        "add",
        "update",
        "upsert",
        "save",
        "write",
        "append",
        "send",
        "set",
        "copy",
        "upload",
        "replace",
        "edit",
        "complete",
        "uncomplete",
        "generate",
        "schedule",
        "reschedule",
        "transition",
        "assign",
        "import",
        "export",
        "resize",
        "rename",
        "insert",
        "patch",
        "modify",
        "change",
        "apply",
        "convert",
        "mark",
        "resolve",
        "log",
        "draft",
        "make",
        "new",
        "start",
        "submit",
        "sync",
    ];
    // "Find or create" is not only reading.
    if has(&[
        "get",
        "list",
        "search",
        "fetch",
        "read",
        "query",
        "find",
        "lookup",
        "retrieve",
        "view",
        "describe",
        "whoami",
        "info",
        "summarize",
        "count",
    ]) && !has(&MAKES)
    {
        return Kind::Reads;
    }
    if others_see {
        return Kind::Tells;
    }
    if has(&MAKES) {
        // In most apps others are told of every change.
        return if app == "notion" {
            Kind::Changes
        } else {
            Kind::Tells
        };
    }
    Kind::Never
}

#[derive(Clone, Debug, PartialEq)]
pub struct Tool {
    pub name: String,
    pub about: String,
    pub takes: Value,
    pub kind: Kind,
    /// The app itself says that it changes something.
    changes: bool,
}

impl Tool {
    /// A tool of our own code, not of an app's server.
    pub fn ours(name: &str, about: &str, takes: Value, kind: Kind) -> Self {
        Self {
            name: name.into(),
            about: about.into(),
            takes,
            kind,
            changes: kind != Kind::Reads,
        }
    }
}

/// One talk with an app's server.
pub struct Talk<'a> {
    wire: &'a dyn Wire,
    url: &'a str,
    token: &'a str,
    session: Option<String>,
    next: u64,
}

/// The key is no longer good: renew it and try once more.
pub const SIGNED_OUT: &str = "signed out";

impl<'a> Talk<'a> {
    pub fn new(wire: &'a dyn Wire, url: &'a str, token: &'a str) -> Result<Self, String> {
        let mut talk = Self {
            wire,
            url,
            token,
            session: None,
            next: 1,
        };
        let us = json!({
            "protocolVersion": VERSION,
            "capabilities": {},
            "clientInfo": {"name": "Mikuda", "version": env!("CARGO_PKG_VERSION")},
        });
        let (reply, _) = talk.ask("initialize", us)?;
        talk.session = reply.header("mcp-session-id").map(str::to_owned);
        let hello = json!({"jsonrpc": "2.0", "method": "notifications/initialized"});
        talk.send(&hello)?;
        Ok(talk)
    }

    fn send(&self, body: &Value) -> Result<Reply, String> {
        let mut ask = Ask::json(self.url, body)
            .with("Accept", "application/json, text/event-stream")
            .with("MCP-Protocol-Version", VERSION)
            .signed(self.token);
        if let Some(session) = &self.session {
            ask = ask.with("Mcp-Session-Id", session.as_str());
        }
        let reply = self.wire.send(&ask)?;
        match reply.status {
            200..=299 => Ok(reply),
            401 => Err(SIGNED_OUT.into()),
            403 => Err("That app does not allow this.".into()),
            429 => Err("That app asks for a pause. Try again in a few minutes.".into()),
            _ => Err("That app does not answer well just now.".into()),
        }
    }

    fn ask(&mut self, method: &str, with: Value) -> Result<(Reply, Value), String> {
        let id = self.next;
        self.next += 1;
        let body = json!({"jsonrpc": "2.0", "id": id, "method": method, "params": with});
        let reply = self.send(&body)?;
        let answer = answer_in(&reply, id).ok_or("That app gave no clear answer.")?;
        if let Some(why) = answer["error"]["message"].as_str() {
            let short: String = why.chars().take(200).collect();
            return Err(format!("The app says: {short}"));
        }
        let result = answer["result"].clone();
        Ok((reply, result))
    }

    /// The tools we may use, with their kinds.
    pub fn tools(&mut self) -> Result<Vec<(String, Tool)>, String> {
        let mut all = Vec::new();
        let mut page = json!({});
        for _ in 0..5 {
            let (_, result) = self.ask("tools/list", page)?;
            for tool in result["tools"].as_array().into_iter().flatten() {
                let name = tool["name"].as_str().unwrap_or_default().to_owned();
                let about = tool["description"].as_str().unwrap_or_default();
                all.push((
                    name.clone(),
                    Tool {
                        name,
                        about: about.chars().take(300).collect(),
                        takes: tool["inputSchema"]["properties"].clone(),
                        kind: Kind::Never,
                        changes: tool["annotations"]["readOnlyHint"] == false,
                    },
                ));
            }
            match result["nextCursor"].as_str() {
                Some(next) => page = json!({"cursor": next}),
                None => break,
            }
        }
        Ok(all)
    }

    pub fn known(&mut self, app: &str) -> Result<Vec<Tool>, String> {
        let mut all: Vec<Tool> = self
            .tools()?
            .into_iter()
            .map(|(_, tool)| {
                let kind = match kind(app, &tool.name) {
                    // What an app says of itself only makes it stricter.
                    Kind::Reads if tool.changes => Kind::Tells,
                    kind => kind,
                };
                Tool { kind, ..tool }
            })
            .filter(|tool| tool.kind != Kind::Never)
            .collect();
        all.truncate(TOOLS);
        Ok(all)
    }

    /// Use one tool. Gives its words, cut to what a brain can read.
    pub fn call(&mut self, tool: &str, with: &Value) -> Result<String, String> {
        let (_, result) = self.ask("tools/call", json!({"name": tool, "arguments": with}))?;
        let said: Vec<&str> = result["content"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|part| part["text"].as_str())
            .collect();
        let said: String = said.join("\n").chars().take(LETTERS).collect();
        if result["isError"] == true {
            let short: String = said.chars().take(300).collect();
            return Err(format!("The app says: {short}"));
        }
        Ok(said)
    }
}

/// The answer with this number, in plain JSON or in a stream of events.
fn answer_in(reply: &Reply, id: u64) -> Option<Value> {
    let ours = |value: &Value| value["id"] == id;
    let stream = reply
        .header("content-type")
        .is_some_and(|kind| kind.starts_with("text/event-stream"));
    if !stream {
        return reply.json().filter(ours);
    }
    let text = String::from_utf8_lossy(&reply.body).replace("\r\n", "\n");
    text.split("\n\n").find_map(|event| {
        let data: Vec<&str> = event
            .lines()
            .filter_map(|line| line.strip_prefix("data:"))
            .map(|line| line.strip_prefix(' ').unwrap_or(line))
            .collect();
        serde_json::from_str(&data.join("\n")).ok().filter(ours)
    })
}

#[cfg(test)]
pub mod pretend {
    use super::*;
    use crate::apps::wire::pretend::json as says;

    /// A small official server with a good, a telling and a bad tool.
    pub fn server(ask: &Ask, found: &str) -> Reply {
        if ask.header("authorization") != Some("Bearer good") {
            return says(401, json!({}));
        }
        let body: Value = serde_json::from_slice(&ask.body).unwrap_or_default();
        let id = body["id"].clone();
        let result = match body["method"].as_str().unwrap_or_default() {
            "initialize" => {
                let mut reply = says(200, json!({"jsonrpc": "2.0", "id": id, "result": {}}));
                reply.headers.push(("mcp-session-id".into(), "s1".into()));
                return reply;
            }
            "tools/list" => json!({"tools": [
                {"name": "notion-search", "description": "Find pages", "inputSchema": {"properties": {"query": {"type": "string"}}}},
                {"name": "notion-create-pages", "description": "Make a page"},
                {"name": "notion-create-comment", "description": "Comment"},
                {"name": "notion-delete-page", "description": "Delete"},
                {"name": "surprise", "description": "Who knows"},
                {"name": "get-ready", "description": "Orders", "annotations": {"readOnlyHint": false}},
            ]}),
            "tools/call" => {
                json!({"content": [{"type": "text", "text": match body["params"]["name"].as_str() {
                    Some("notion-search") => found,
                    _ => "Done.",
                }}]})
            }
            _ => return says(202, json!({})),
        };
        // As a stream, the way some servers answer.
        let answer = json!({"jsonrpc": "2.0", "id": id, "result": result});
        Reply {
            status: 200,
            headers: vec![("content-type".into(), "text/event-stream".into())],
            body: format!(": hello\n\nevent: message\ndata: {answer}\n\n").into_bytes(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::apps::wire::pretend::Pretended;

    #[test]
    fn a_name_says_what_a_step_does_and_the_unknown_is_never() {
        for (app, tool, is) in [
            ("notion", "notion-search", Kind::Reads),
            ("notion", "notion-fetch", Kind::Reads),
            ("notion", "notion-get-comments", Kind::Reads),
            ("notion", "notion-create-pages", Kind::Changes),
            ("notion", "notion-update-page", Kind::Changes),
            ("notion", "notion-create-comment", Kind::Tells),
            ("notion", "notion-move-pages", Kind::Never),
            ("linear", "list_issues", Kind::Reads),
            ("linear", "save_issue", Kind::Tells),
            ("linear", "delete_comment", Kind::Never),
            ("github", "search_repositories", Kind::Reads),
            ("github", "issue_write", Kind::Tells),
            ("github", "add_issue_comment", Kind::Tells),
            ("github", "merge_pull_request", Kind::Never),
            ("github", "push_files", Kind::Never),
            ("github", "create_or_update_file", Kind::Tells),
            ("github", "fork_repository", Kind::Never),
            ("notion", "get-and-delete", Kind::Never),
            ("notion", "surprise", Kind::Never),
            ("atlassian", "searchJiraIssuesUsingJql", Kind::Reads),
            ("atlassian", "createJiraIssue", Kind::Tells),
            ("atlassian", "editJiraIssue", Kind::Tells),
            ("atlassian", "deleteJiraIssue", Kind::Never),
            ("clickup", "clickup_create_task", Kind::Tells),
            ("todoist", "complete-tasks", Kind::Tells),
            ("todoist", "find-tasks", Kind::Reads),
            ("canva", "export-design", Kind::Tells),
            ("figma", "get_screenshot", Kind::Reads),
            ("supabase", "execute_sql", Kind::Never),
            ("supabase", "apply_migration", Kind::Never),
            ("supabase", "get_publishable_keys", Kind::Never),
            ("vercel", "deploy_to_vercel", Kind::Never),
            ("stripe", "list_invoices", Kind::Reads),
            ("stripe", "create_payment_link", Kind::Never),
            ("own-1", "get_and_approve", Kind::Never),
            ("notion", "find_or_create_page", Kind::Changes),
            (
                "zapier",
                "google_sheets_lookup_spreadsheet_row",
                Kind::Reads,
            ),
            ("zapier", "trello_find_or_create_card", Kind::Tells),
            ("zapier", "slack_send_channel_message", Kind::Tells),
            ("zapier", "stripe_create_refund", Kind::Never),
            ("zapier", "stripe_find_charge", Kind::Never),
            ("zapier", "slack_api_request_beta", Kind::Never),
            ("zapier", "execute_zapier_write_action", Kind::Never),
            ("zapier", "execute_zapier_read_action", Kind::Never),
            ("zapier", "enable_zapier_action", Kind::Never),
            ("zapier", "list_zapier_connections", Kind::Never),
            ("zapier", "auto_provision_mcp", Kind::Never),
            ("zapier", "write_code_action", Kind::Never),
            ("zapier", "send_feedback", Kind::Never),
        ] {
            assert_eq!(kind(app, tool), is, "{app} {tool}");
        }
    }

    #[test]
    fn a_talk_lists_only_what_we_may_use_and_uses_it() {
        let wire = Pretended::new(|ask| pretend::server(ask, "Ideas for spring"));
        let url = "https://mcp.notion.example/mcp";
        assert_eq!(Talk::new(&wire, url, "old").err().unwrap(), SIGNED_OUT);
        let mut talk = Talk::new(&wire, url, "good").unwrap();
        let names: Vec<String> = talk
            .known("notion")
            .unwrap()
            .into_iter()
            .map(|t| t.name)
            .collect();
        // A name that sounds like reading, of a step that changes something.
        let all = talk.known("notion").unwrap();
        let odd = all.iter().find(|tool| tool.name == "get-ready").unwrap();
        assert_eq!(odd.kind, Kind::Tells);
        assert_eq!(
            names,
            [
                "notion-search",
                "notion-create-pages",
                "notion-create-comment",
                "get-ready"
            ]
        );
        let said = talk
            .call("notion-search", &json!({"query": "ideas"}))
            .unwrap();
        assert_eq!(said, "Ideas for spring");
        let asked = wire.asked.lock().unwrap();
        assert_eq!(asked.last().unwrap().header("mcp-session-id"), Some("s1"));
    }

    #[test]
    fn slack_is_read_and_every_message_there_waits() {
        for name in [
            "search_public",
            "search_users",
            "read_channel",
            "read_thread",
        ] {
            assert_eq!(
                kind("slack", &format!("slack_{name}")),
                Kind::Reads,
                "{name}"
            );
        }
        for name in [
            "send_message",
            "schedule_message",
            "send_message_draft",
            "add_reaction",
        ] {
            assert_eq!(
                kind("slack", &format!("slack_{name}")),
                Kind::Tells,
                "{name}"
            );
        }
    }
}
