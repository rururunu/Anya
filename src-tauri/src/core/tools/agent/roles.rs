use super::{json, ToolError, Value};

struct Role {
    id: &'static str,
    trigger: &'static str,
    instructions: &'static str,
    read_only: bool,
}

const ROLES: &[Role] = &[
    Role {
        id: "Explore",
        trigger: "Use proactively for broad file discovery, code search and tracing dependencies.",
        instructions: include_str!("../../../../prompts/skills/explore.md"),
        read_only: true,
    },
    Role {
        id: "Plan",
        trigger: "Design an implementation across components before edits.",
        instructions: "Inspect the relevant constraints. Return ordered implementation steps, affected paths, trade-offs and verification checks. Leave execution to the parent.",
        read_only: true,
    },
    Role {
        id: "Analyze",
        trigger: "Use proactively to diagnose resource usage, logs or datasets before producing a chart, report or fix.",
        instructions: "Check units, totals, overlaps and missing data. Rank likely causes by measured impact, separate facts from estimates and identify uncertainty. Return evidence for the parent's deliverable.",
        read_only: true,
    },
    Role {
        id: "Research",
        trigger: "Compare sources or investigate external documentation.",
        instructions: include_str!("../../../../prompts/skills/research.md"),
        read_only: true,
    },
    Role {
        id: "Review",
        trigger: "Independently check changes, regressions or the evidence behind a conclusion.",
        instructions: "Inspect the work independently. Report concrete defects by severity, with locations, supporting evidence and verification gaps. Say when no defect is established.",
        read_only: true,
    },
    Role {
        id: "general-purpose",
        trigger: "Handle multi-step assignments including authorized edits. Use this role for scoped_write.",
        instructions: "Complete the bounded assignment within the granted permissions. Report changes, verification and remaining gaps.",
        read_only: false,
    },
];

pub(super) fn schema() -> Value {
    let mut description = String::from(
        "Choose a specialist by assignment. Specialists are read-only except general-purpose.",
    );
    for role in ROLES {
        description.push_str(&format!("\n{}: {}", role.id, role.trigger));
    }
    json!({
        "type": "string",
        "enum": ROLES.iter().map(|role| role.id).collect::<Vec<_>>(),
        "description": description
    })
}

// Omitted for legacy callers, skills and DSH. Only trusted catalog text enters the system prompt.
#[derive(Clone, Copy, Default)]
pub(super) struct Assignment {
    pub instructions: Option<&'static str>,
    pub read_only: bool,
}

pub(super) fn resolve(args: &Value) -> Result<Assignment, ToolError> {
    let Some(id) = args.get("subagent_type") else {
        return Ok(Assignment::default());
    };
    let role = ROLES
        .iter()
        .find(|role| id == role.id)
        .ok_or_else(|| ToolError::new("Unknown subagent_type. Choose a listed role."))?;
    if role.read_only && (args["mode"] == "scoped_write" || args.get("writable_paths").is_some()) {
        return Err(ToolError::new(
            "Read-only specialists cannot take scoped_write assignments",
        ));
    }
    Ok(Assignment {
        instructions: Some(role.instructions),
        read_only: role.read_only,
    })
}
