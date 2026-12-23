// Import the model-facing contracts from a single committed upstream revision.
import { execFileSync } from 'node:child_process';
import { readFile, writeFile } from 'node:fs/promises';
import { resolve } from 'node:path';

const args = process.argv.slice(2);
const check = args.includes('--check');
const [checkout = '../deepseek-harness'] = args.filter(arg => arg !== '--check');
const root = resolve(checkout);
const output = new URL('../src-tauri/prompts/dsh/', import.meta.url);
const git = (...args) => execFileSync('git', args, { cwd: root, encoding: 'utf8' });
const commit = git('rev-parse', 'HEAD').trim();
const upstream = path => git('show', commit + ':' + path).replaceAll('\r\n', '\n');
const web = 'snapshots/web/fresh-round-trip/';
const windows = 'snapshots/session/pwsh-tool-turn/';
const plan = 'snapshots/sdk/plan-review/';
const schemas = dir => JSON.parse(upstream(dir + 'tool-schemas.expected.json'));
const standard = schemas(web).initial;
const powershell = schemas(windows).initial;
const planMode = schemas(plan).changes.flat();
const profiles = new Map();
for (const [profile, tools] of [
  ['session/office-skills', ['document_convert', 'document_recalculate', 'document_render']],
  ['session/session-list-tools', ['list_session', 'list_workspace']],
  ['web/session-send-message', ['session_send_message']],
  ['session/terminal-panel-tools', ['user_terminal_list', 'user_terminal_read']],
  ['session/worktree', ['enter_worktree', 'exit_worktree']],
]) {
  const snapshot = schemas('snapshots/' + profile + '/');
  const group = profile === 'session/office-skills' ? snapshot.changes.flat() : snapshot.initial;
  for (const name of tools) profiles.set(name, group);
}

const names = [
  'read', 'read_image', 'write', 'edit', 'glob', 'grep', 'todo_write', 'ask_user_question',
  'skill', 'job_output', 'job_list', 'job_kill', 'web_search', 'web_fetch', 'pwsh', 'bash',
  'subagent', 'present', 'exit_plan_mode',
  'apply_patch', 'schedule_edit', 'schedule_view', ...profiles.keys(),
];

function unique(matches, label) {
  if (matches.length !== 1) throw new Error('Expected one upstream ' + label + ', found ' + matches.length);
  return matches[0];
}

function adapt({ name, description, parameters }) {
  const props = parameters.properties;
  if (['write', 'edit', 'apply_patch', 'pwsh', 'bash'].includes(name)) {
    delete props.sandbox_permissions;
    delete props.justification;
  }
  if (name === 'bash' || name === 'pwsh') {
    description = description
      .replace(/ Managed [^.]+ variables expose current harness environment facts\./, '')
      .replace(/Long output is truncated to its tail;[^.]+\./, 'Output is capped at 1 MiB.')
      .replace(/ Commands may run under a file sandbox;[\s\S]+$/, '');
  }
  // The bundled office runtime supports LibreOffice, not the separate Poppler renderer.
  if (name === 'document_render') {
    delete props.renderer;
    props.input.description = props.input.description.replace('odp, or pdf', 'or odp');
  }
  if (name === 'todo_write') {
    description = description.replace(/keep the todos being worked on ([^,]+), several only when work runs in parallel/, 'keep exactly one todo $1');
  }
  if (name === 'subagent') {
    for (const key of ['name', 'provider', 'model', 'reasoning_effort']) delete props[key];
    description = "Delegate a self-contained task to a subagent (a separate agent that works in its own context) to offload focused, independent work — research, a scoped implementation, an analysis — so it does not consume this conversation's context. The subagent returns its result, not its intermediate steps. This tool starts an independently managed subagent and immediately returns its name. If you are still online when it finishes, the runtime automatically delivers its completion notice. The notice includes the final answer unless the child sent you a message just before finishing. This backend does not accept follow-up messages.";
  }
  if (name === 'schedule_edit' || name === 'schedule_view') {
    parameters.required = (parameters.required ?? []).filter(key => key !== 'id');
    if (!parameters.required.length) delete parameters.required;
    props.id.description = 'Omit in a dedicated task conversation to use its current task. Supply the task id in the source conversation.';
  }
  if (name === 'schedule_edit') {
    for (const key of ['rrule', 'target', 'expectedUpdatedAt']) delete props[key];
    description = 'Update a scheduled task in place by id, including its timing (spec), title, prompt or active state, or delete it. Use this from the task conversation or the conversation that created it.';
    props.spec = {
      type: 'object',
      description: 'Replacement timing. Use once with atMs (Unix milliseconds), interval with everyMinutes, daily with time (local HH:MM), weekdays for one Monday–Friday task with time, or weekly with weekday (Monday=0) and time.',
      properties: {
        type: { type: 'string', enum: ['once', 'interval', 'daily', 'weekdays', 'weekly'] },
        atMs: { type: 'integer' }, everyMinutes: { type: 'integer', minimum: 1, maximum: 10080 },
        time: { type: 'string' }, weekday: { type: 'integer', minimum: 0, maximum: 6 },
      },
      required: ['type'],
    };
    props.title.description = 'New task name of at most 80 characters.';
    props.active.description = 'Pause or resume the scheduled task.';
  }
  if (name === 'list_session') description = 'List current or archived Anya conversations by most recent activity, optionally within one workspace.';
  if (name === 'user_terminal_list') description = 'List the user-controlled workbench terminal available to this conversation, including its id and start directory.';
  for (const key of parameters.required ?? []) {
    if (!Object.hasOwn(props, key)) throw new Error(name + ' requires unmapped parameter ' + key);
  }
  return { type: 'function', function: { name, description, parameters } };
}

const tools = names.map(name => {
  const profile = profiles.get(name) ?? (name === 'pwsh' ? powershell : name === 'exit_plan_mode' ? planMode : standard);
  return adapt(unique(profile.filter(tool => tool.name === name), name));
});

const paragraphs = dir => upstream(dir + 'system-prompt.expected.md').trim().split(/\n\n+/);
const standardPrompt = paragraphs(web);
const windowsPrompt = paragraphs(windows);
const identity = unique(standardPrompt.filter(text => text.startsWith('You are an AI agent powered by ')), 'identity');
const systemSource = upstream('packages/core/system-prompt/src/index.ts');
const orderBlock = systemSource.match(/const SECTION_ORDERS = \{([\s\S]*?)\}/)?.[1];
if (!orderBlock) throw new Error('Missing upstream section order');
const orders = Object.fromEntries([...orderBlock.matchAll(/([A-Z_]+):\s*(-?\d+)/g)].map(([, key, n]) => [key, Number(n)]));

const sections = [
  ['tool:read', 'Use the read tool'],
  ['tool:write', 'Read an existing file before overwriting'],
  ['tool:edit', 'Read a file before editing'],
  ['tool:apply_patch', 'Prefer apply_patch over separate edit calls'],
  ['tool:glob', 'Use the glob tool'],
  ['tool:grep', 'Use the grep tool'],
  ['tool:jobs', 'Track every background job'],
  ['tool:schedule', 'Only create or modify scheduled tasks'],
  ['tool:web_search', 'web_search results'],
  ['tool:web_fetch', 'web_fetch returns'],
  ['tool:pwsh', 'Non-zero exits are reported'],
  ['tool:bash', 'Check the [exit code:'],
  ['ui:deliverable-file-references', 'Prefer showing the primary results'],
].map(([name, prefix]) => {
  const prompt = name === 'tool:pwsh' ? windowsPrompt : standardPrompt;
  const key = name === 'ui:deliverable-file-references' ? 'DELIVERABLE_FILE_REFERENCES' : name.replace(':', '_').toUpperCase();
  if (!Object.hasOwn(orders, key)) throw new Error('Missing upstream section order for ' + name);
  return { name, order: orders[key], text: unique(prompt.filter(text => text.startsWith(prefix)), name) };
});

const json = value => JSON.stringify(value, null, 2) + '\n';
const files = {
  'tools.json': json(tools),
  'sections.json': json(sections),
  'tools.md': sections.map(section => section.text).join('\n\n') + '\n',
  'identity.md': identity + '\n\nUser requests originate on the desktop unless this turn has the paired-phone origin instruction.\n',
  'SOURCE.json': json({ repository: 'https://github.com/deepseek-ai/deepseek-harness', commit, tools: names }),
  'LICENSE': upstream('LICENSE'),
};
for (const [name, content] of Object.entries(files)) {
  const path = new URL(name, output);
  if (check) {
    if ((await readFile(path, 'utf8')).replaceAll('\r\n', '\n') !== content) throw new Error('Out of sync: ' + name);
  } else {
    await writeFile(path, content);
  }
}
console.log('%s %d tools and %d prompt sections at %s', check ? 'Verified' : 'Synced', tools.length, sections.length, commit);
