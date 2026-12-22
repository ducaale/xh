Thank you for your interest in xh!

## Opening issues

- Check if there's an existing issue.

- Bug reports are welcome.

    - If applicable:

        - Explain how to reproduce the issue.

        - Run `xh` with `--debug` and post the output. (Make sure you redact any secrets.)

        - Try the same thing with `curl` (or another tool/library) for comparison.

    - Anything confusing might count as a bug.

        - Even if it's technically correct.

    - Explain why the bug matters (to you or in general). This makes it more likely to get fixed.

- Feature requests are welcome.

- Anything else is welcome.

## Opening pull requests

- Features and enhancements usually need to be discussed in an [issue](https://github.com/ducaale/xh/issues) first.

    - To decide how they should work.

    - To decide whether we want them at all.

    - If you're unsure whether an issue is ready to implement you can always ask.

- Simple bugfixes can get a pull request without an issue.

    - But making an issue is always OK.

## LLM/AI policy

*(Inspired by [the Rust project's LLM policy](https://forge.rust-lang.org/policies/llm-usage.html).)*

### Not allowed

- **Don't use an LLM to write Github comments.**

    - That includes issues, pull requests, replies.

    - *Exception:* Machine translation to English is okay.

        - Consider posting the original untranslated text too.

    - *Exception:* You can quote an LLM if this doesn't replace your own words.

- **Don't use an LLM to write code.**

    - That includes documentation, tests, commit messages.

    - Remember that you can make an [issue](https://github.com/ducaale/xh/issues) instead.

    - *Exception:* Throwaway code outside a pull request.

### Allowed

- Using LLMs to review code locally.

- Using LLMs to find bugs.

    - An [issue](https://github.com/ducaale/xh/issues) can be as valuable as a pull request.

- Using LLMs for research.

**Keep your own judgment.** Don't report anything you don't understand. Beware of mistakes and outdated knowledge.

## Design notes

- Be pleasant to use.

- Be compatible with [HTTPie](https://github.com/httpie/cli/):

    - Pay attention to what HTTPie does.

    - Search HTTPie's issue tracker for prior work.

    - Diverge from HTTPie only when there's a good reason to do so.

- Pay attention to other HTTP clients. Especially [curl](https://curl.se/).

    - Use curl's interface if we can't think of something better.

        - We can often think of something better.

    - curl's behavior (e.g.: how it handles a certain header) is a good start.

        - curl is often sloppy but less sloppy than HTTPie.

    - See also: RFCs, web browsers, `wget`, `reqwest`/`hyper`, other HTTP libraries.

    - (This is a great opportunity to learn!)
