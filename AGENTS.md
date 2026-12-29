# Rules for AI agents and contributors

Read [docs/DEVELOPING.md](docs/DEVELOPING.md) before changing code: it says what belongs where, how to test, and how notes are stored. Releases follow [docs/GITHUB-RELEASES.md](docs/GITHUB-RELEASES.md). Update these documents instead of adding new ones. These rules apply to every change.

## Keep the product small

FreeInk is for writing by hand, working on PDF and Word files, and keeping those notes safe. It is free and works offline without an account. The pen comes first: nothing may make writing slower, or put notes or the quality of a PDF at risk.

- **Start from a real need.** Say who has which problem today. Solve that problem, not only the feature that was suggested, and not because another app has it.
- **Add last.** First fix, simplify or make easier to find what is there. Then build the smallest version that solves the need. Prefer a good default to a new setting.
- **Easy without a manual.** People who know little about computers use FreeInk. Common actions stay a click away, rare ones stay out of sight.
- **Count the cost for years:** Windows, Mac, both languages, old notes, sync, tests and the guide. If the cost is larger than the use, say so and suggest something smaller.
- **Each platform has its job.** Windows with a pen tablet comes first, and the Mac app does the same. Code for one system only covers what that system does differently. The web version is a companion and the server only syncs: neither has to match the app.
- **The owner decides** what is added or taken away. Suggest ideas of your own instead of building them, and ask before removing something that people use.

## Codebase Maintainability Rules

- Prefer simplicity over cleverness.
- Reuse existing implementations before introducing new ones.
- Remove obsolete code when replacing an implementation.
- Never introduce unnecessary abstractions, wrappers, or dependencies.
- Keep modules focused and responsibilities clearly separated.
- Fix root causes rather than accumulating workarounds.
- Preserve architectural boundaries between crates.
- Avoid speculative features and premature optimization.
- Require regression tests for behavioral changes.
- Keep architecture documentation synchronized with the implementation.
- Explain significant increases in codebase complexity.
- Treat maintainability as a core requirement, not an optional improvement.

**The goal is not to minimize lines of code, but to minimize unnecessary complexity.**

## Clean up from time to time

After a few releases, or when the owner asks, look over the whole repository. Do it as its own work, never inside a feature or a fix.

- **Look first.** List what costs time or causes bugs, worst first, with the file and the reason. No finding is a good result, too. Small safe ones can be fixed at once, the owner decides about larger ones.
- **Remove before you rearrange:** dead code, second copies, options and dependencies that nothing needs, and `shortcut:` comments whose limit is reached. Search the whole repository for uses first, also tests, scripts, workflows and names in text.
- **Simplify** where the code is harder than its job. Split a file only if it does two jobs, see [Keep it tidy](docs/DEVELOPING.md#keep-it-tidy).
- **Move code between modules or change the architecture** only for a problem that exists now, such as two places that must always change together. Taste, age and length alone are no reasons.
- **Nothing changes for the user.** Old notes, backups, settings, sync and updates from old versions keep working. Code that looks dead may serve them: [legacy-electron](legacy-electron/) and reading old formats stay until the owner says otherwise. If no test covers what you touch, write one first. Measure before and after when it touches the pen, drawing, opening or saving.
- One kind of change in each commit, and the documents with it. Say what became simpler. If nothing did, leave it as it was.
