# Running a grid-world job from Elixir

How much does Elixir need to know about mining? Very little.
An OTP supervisor looks after one `ScenarioWorker`. The worker asks
the Rust CLI to run a scenario and reads the result. Rust handles
the work, the world and the replay.

The Mars simulation runs separately. You can leave Elixir out of it.

## Try a request

You'll need Cargo on your path and Elixir 1.17 or later in the 1.x series.
There are no Hex dependencies. From the repository root, run

```sh
cd adapters/beam
mix format --check-formatted
mix test
iex -S mix
```

In IEx, try the same [scheduled mining](../../scenarios/scheduled-mining/README.md)
job you'd run from the command line.

```elixir
alias AutonomyKernelBeam.{Messages, ScenarioWorker}
request = %Messages.RunScenarioRequest{request_id: 42, scenario_name: "scheduled-mining"}
result = ScenarioWorker.run_scenario(ScenarioWorker, request)
{result.request_id, result.status, result.events, result.final_tick, result.replay_verified}
# {42, :ok, 14, 2, true}
```

The 42 is yours. The worker returns it so you can match the reply
to your request. Use `result.raw_output` to see what Rust printed.

## If a request fails

[The CLI adapter](lib/autonomy_kernel_beam/rust_cli.ex) accepts
`mining-bootstrap`, `worker-failure`, `policy-gate`, `scheduled-mining`
and `proposal-adapter`. For an `ExportArtifactRequest`, use `"text"`
or `"lines"` as the format.

- `:unsupported_scenario` or `:unsupported_artifact_format` means the
  worker declined the request before starting Cargo.
- `:rust_cli_failed` means it couldn't start the command or the command
  exited with an error. Check the response's `error` field.
- `:parse_failed` means the scenario ran but the
  [parser](lib/autonomy_kernel_beam/rust_cli_parser.ex) couldn't read the summary.

The adapter passes a fixed list of arguments to `System.cmd/3`.
Each call starts a fresh run. Restarting the Elixir worker doesn't
resume an interrupted simulation.
