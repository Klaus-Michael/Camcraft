//! GraphQL query, JSON parsing, and cursor pagination for `reviewed_heads` (#5280).
//! Provenance: our own review process tooling and `crate::json` RFC 8259 reader.

use crate::json::{self, Json};
use crate::reviewed_heads::{ReadyPr, ReviewRecord};

pub(crate) const PR_QUERY: &str = "query($owner:String!, $name:String!, $number:Int!) { repository(owner:$owner, name:$name) { pullRequest(number:$number) { number isDraft state createdAt headRefOid body author { login } closingIssuesReferences(first:50) { nodes { number } } commits(last:100) { nodes { commit { message oid committedDate } } } files(first:100) { pageInfo { hasNextPage endCursor } nodes { path } } reviews(first:100) { pageInfo { hasNextPage endCursor } nodes { author { login } editor { login } lastEditedAt submittedAt body } } comments(first:100) { pageInfo { hasNextPage endCursor } nodes { author { login } editor { login } lastEditedAt createdAt body } } } } }";

fn parse_record(node: &Json, ts_key: &str) -> Option<ReviewRecord> {
    let author = node.get("author")?.text("login")?.to_string();
    let editor = node.get("editor").and_then(|e| e.text("login")).map(str::to_string);
    let last_edited_at = node.text("lastEditedAt").map(str::to_string);
    let timestamp = node.text(ts_key).unwrap_or_default().to_string();
    let body = node.text("body").unwrap_or_default().to_string();
    Some(ReviewRecord { author, editor, last_edited_at, timestamp, body })
}

fn page_cursor(conn: &Json) -> Option<String> {
    let info = conn.get("pageInfo")?;
    if info.get("hasNextPage")?.is_true() {
        info.text("endCursor").map(str::to_string)
    } else {
        None
    }
}

fn page_conn(
    (owner, name, num_s): (&str, &str, &str),
    field: &str,
    selection: &str,
    mut cursor: Option<String>,
    gh: &mut impl FnMut(&[&str]) -> Result<String, String>,
    mut on_node: impl FnMut(&Json),
) -> Result<(), String> {
    while let Some(after) = cursor {
        let q = format!(
            "query($owner:String!, $name:String!, $number:Int!, $after:String!) {{ repository(owner:$owner, name:$name) {{ pullRequest(number:$number) {{ {field}(first:100, after:$after) {{ pageInfo {{ hasNextPage endCursor }} nodes {{ {selection} }} }} }} }} }}"
        );
        let raw = gh(&[
            "api",
            "graphql",
            "-f",
            &format!("query={q}"),
            "-F",
            &format!("owner={owner}"),
            "-F",
            &format!("name={name}"),
            "-F",
            &format!("number={num_s}"),
            "-F",
            &format!("after={after}"),
        ])?;
        let doc = json::parse(&raw).ok_or_else(|| format!("bad graphql page JSON for #{num_s} {field}"))?;
        let conn = doc
            .get("data")
            .and_then(|d| d.get("repository"))
            .and_then(|r| r.get("pullRequest"))
            .and_then(|p| p.get(field))
            .ok_or_else(|| format!("missing {field} connection for #{num_s}"))?;
        for node in conn.get("nodes").map(Json::items).unwrap_or_default() {
            on_node(node);
        }
        cursor = page_cursor(conn);
    }
    Ok(())
}

/// Parse one GraphQL `pullRequest` JSON response into a [`ReadyPr`] (if open and not draft).
pub fn parse_pr_json(
    raw: &str,
    owner: &str,
    name: &str,
    num: u32,
    mut gh: impl FnMut(&[&str]) -> Result<String, String>,
) -> Result<Option<ReadyPr>, String> {
    let doc = json::parse(raw).ok_or_else(|| format!("bad graphql JSON for #{num}"))?;
    let pr = doc
        .get("data")
        .and_then(|d| d.get("repository"))
        .and_then(|r| r.get("pullRequest"))
        .ok_or_else(|| format!("missing pullRequest in graphql response for #{num}"))?;
    if pr.get("isDraft").is_some_and(Json::is_true) || pr.text("state") != Some("OPEN") {
        return Ok(None);
    }
    let author = pr.get("author").and_then(|a| a.text("login")).unwrap_or_default().to_string();
    let head = pr.text("headRefOid").ok_or_else(|| format!("missing headRefOid for #{num}"))?.to_string();
    let created_at = pr.text("createdAt").unwrap_or_default().to_string();
    let body = pr.text("body").unwrap_or_default().to_string();

    let mut closing_issues = Vec::new();
    if let Some(nodes) = pr.get("closingIssuesReferences").and_then(|c| c.get("nodes")) {
        for n in nodes.items() {
            if let Some(Json::Num(v)) = n.get("number")
                && *v >= 0.0
            {
                closing_issues.push(*v as u32);
            }
        }
    }
    let mut commit_messages = Vec::new();
    // #8139: the commit date of the head commit (`oid` == `headRefOid`) is
    // the proxy for the head push time. When the head commit is not in the
    // fetched commits, it stays `None` and the edit check is skipped.
    let mut head_committed_date = None;
    if let Some(nodes) = pr.get("commits").and_then(|c| c.get("nodes")) {
        for n in nodes.items() {
            let Some(commit) = n.get("commit") else { continue };
            if let Some(msg) = commit.text("message") {
                commit_messages.push(msg.to_string());
            }
            if head_committed_date.is_none()
                && commit.text("oid") == Some(head.as_str())
            {
                head_committed_date = commit.text("committedDate").map(str::to_string);
            }
        }
    }

    let num_s = num.to_string();
    let mut files = Vec::new();
    if let Some(conn) = pr.get("files") {
        for n in conn.get("nodes").map(Json::items).unwrap_or_default() {
            if let Some(p) = n.text("path") {
                files.push(p.to_string());
            }
        }
        page_conn((owner, name, &num_s), "files", "path", page_cursor(conn), &mut gh, |n| {
            if let Some(p) = n.text("path") {
                files.push(p.to_string());
            }
        })?;
    }

    let mut records = Vec::new();
    if let Some(conn) = pr.get("reviews") {
        for n in conn.get("nodes").map(Json::items).unwrap_or_default() {
            if let Some(r) = parse_record(n, "submittedAt") {
                records.push(r);
            }
        }
        page_conn((owner, name, &num_s), "reviews", "author { login } editor { login } lastEditedAt submittedAt body", page_cursor(conn), &mut gh, |n| {
            if let Some(r) = parse_record(n, "submittedAt") {
                records.push(r);
            }
        })?;
    }
    if let Some(conn) = pr.get("comments") {
        for n in conn.get("nodes").map(Json::items).unwrap_or_default() {
            if let Some(r) = parse_record(n, "createdAt") {
                records.push(r);
            }
        }
        page_conn((owner, name, &num_s), "comments", "author { login } editor { login } lastEditedAt createdAt body", page_cursor(conn), &mut gh, |n| {
            if let Some(r) = parse_record(n, "createdAt") {
                records.push(r);
            }
        })?;
    }

    Ok(Some(ReadyPr { number: num, author, head, head_committed_date, created_at, body, files, closing_issues, commit_messages, records }))
}
