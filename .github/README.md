# GitHub automation policy

GitHub Actions is intentionally disabled for this repository. The
`.github/workflows` directory must contain no workflow YAML files.

Build, test, fuzz, packaging, evidence assembly, and signing are executed by
operator-controlled local or independently hosted runners. Pushing a branch or
opening a pull request must not start a billable GitHub Actions job.
