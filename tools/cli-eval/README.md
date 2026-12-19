# Evaluating `atonacht` with agents

Measures whether agents can use the CLI from its guide alone: each agent
gets `atonacht skill`, the seven tasks in `tasks.md` and a library of its own,
and `check.py` then reads what it left behind. Results and what changed
because of them are in [docs/design/CLI.md](../../docs/design/CLI.md#评估).

```sh
cargo build --release -p atonacht_cli
tools/cli-eval/build.sh /tmp/atonacht-eval/haiku/lib
```

Give each agent a wrapper so that it can only reach its own library:

```sh
printf '#!/bin/sh\nexport ATONACHT_HOME=%s\nexec %s "$@"\n' /tmp/atonacht-eval/haiku/lib "$PWD/target/release/atonacht" > /tmp/atonacht-eval/haiku/atonacht
chmod +x /tmp/atonacht-eval/haiku/atonacht
```

Prompt each agent with `tasks.md`, giving the wrapper as ATONACHT and a scratch
folder as WORKDIR. Ask for the final report the file describes. Then:

```sh
python3 tools/cli-eval/check.py /tmp/atonacht-eval/*/lib
```

The last check, mentions in task 7, is a bonus: the task asks only for a list of the new documents.
