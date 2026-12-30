# Contributing

Thank you for helping. You do not need to write code for it.

- **Something is wrong?** [Report it](https://freeink.huythedev.com/report.html) without an account, or open an [issue](https://github.com/freeink-app/freeink/issues). Say what you did, what happened, and your version and system. An issue is public: leave your own notes out of pictures and files.
- **You found a security hole?** Report it [privately](SECURITY.md), not in an issue.
- **You miss something?** Open an issue and say what you want to do, before you write code. FreeInk stays small, so not every good idea gets in.

## Change the code

1. For more than a small fix, open an issue first, so that no work is for nothing.
2. Read the [rules](AGENTS.md), which are the same for people and AI agents, and the [developer guide](docs/DEVELOPING.md): it says where things are and how notes are stored.
3. Work on a branch, one subject in each pull request to `main`. A change of behavior needs a test. New texts in the app need English and Vietnamese.
4. Run the [checks](docs/DEVELOPING.md#build-and-test) before you push.
5. Say in the pull request what changes for people who use FreeInk, and what you tried by hand. Name the pen or printer if it is about one.

The checks on GitHub start after the maintainer has approved them, so they may wait for a while. Do not raise the version: that belongs to a [release](docs/GITHUB-RELEASES.md).

The server and the web version have their own repositories: [freeink-cloud](https://github.com/freeink-app/freeink-cloud) and [freeink-web](https://github.com/freeink-app/freeink-web).

What you contribute is under the [MIT license](LICENSE) of this repository.
