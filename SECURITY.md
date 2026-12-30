# Security

## Report a hole

**[Report it privately on GitHub](https://github.com/freeink-app/freeink/security/advisories/new).** Only the maintainer sees it. Please do not write about it in an issue, a pull request or the report form of the app before there is a fix.

Say which version and system you use, what somebody could do with it, and the steps to see it. If a file is needed, make one for this. Never send your own notes.

You get an answer there, also about when a fix comes out and whether you want to be named. There is no reward in money.

## Which versions get fixes

Only the [latest release](https://github.com/freeink-app/freeink/releases/latest). FreeInk looks for updates by itself, and a fix comes as a new version.

## What counts

Above all:

- a note, PDF, Word file, picture or `freeink:` link that runs code, or reads or changes files it should not
- an update that installs something other than the release
- notes, keys or passwords of [FreeInk Cloud](https://github.com/freeink-app/freeink-cloud) that somebody else can read. A hole in the server belongs in [its own repository](https://github.com/freeink-app/freeink-cloud/security/advisories/new), one in the web version [there](https://github.com/freeink-app/freeink-web/security/advisories/new)

Known already: the downloads are [not signed yet](docs/CODE-SIGNING.md), and whoever can use your account on your computer can open the notes on it.

Something else is wrong, such as a crash? [Report a problem](https://freeink.huythedev.com/report.html), without an account.
