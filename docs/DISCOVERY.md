# Search and AI discovery plan

This plan covers the project website at [OpenRustDive](https://ayhan-gurbangeldiyev.github.io/openrustdive/) and its [public GitHub repository](https://github.com/ayhan-gurbangeldiyev/openrustdive). The lead maintainer reviews factual claims before publication. Search inclusion and AI citations are external outcomes.

## 1. Publication checklist

- Run `python3 scripts/check_site.py` and check the Website workflow. Verify both published pages return HTTP 200, expose their content without JavaScript and list the intended canonical URLs.
- Check the [project sitemap](https://ayhan-gurbangeldiyev.github.io/openrustdive/sitemap.xml), share preview, favicon and author links. Keep the full project name, founder spelling and repository URL consistent across the homepage, README, GitHub About and JSON-LD.
- Review the project and person entities in the [Schema Markup Validator](https://validator.schema.org/). The source is a SoftwareSourceCode entity. Avoid download, offer, rating or platform-support claims until verifiable.
- Check [host crawler rules](https://ayhan-gurbangeldiyev.github.io/robots.txt) before each rollout. The project subdirectory cannot override host policy. The host currently allows all crawlers. Search crawling and model training are separate choices. Leave root settings under the site owner's control.
- Submit the project sitemap in a verified Google Search Console property and Bing Webmaster Tools if available. Inspect the canonical URLs individually. Do not claim submission until the dashboards confirm it.

## 2. Establish a baseline during the first 28 days

| Search intent | Answer to keep current | Evidence |
| --- | --- | --- |
| What is OpenRustDive? | Early-stage open-source computer use AI agent project in Rust | Homepage introduction and repository |
| Can I install it on macOS, Windows or Linux? | No runnable release yet | Availability section and GitHub releases |
| Does it capture my screen? | Website and current library do not request capture access | Privacy policy, core source and security policy |
| Who maintains it? | Ayhan Gurbangeldiyev | Founder section, GitHub profile and MAINTAINERS.md |
| How can I contribute? | Build the workspace and review proposals | README, roadmap and contribution guide |

Record the date, property, indexed URL count, referring URLs, impressions, clicks, query groups and any crawl errors. Separate branded queries from generic searches. Use aggregate reports only. No visitor tracking is required.

## 3. Monthly review

Compare each 28-day period with the preceding one, with the launch date and content changes noted. Recheck the questions above in public search and AI search surfaces. Record the engine, date, language, answer accuracy and cited URL. Mark unavailable observations as unknown. A single answer is not a ranking or traffic measurement. If a response overstates capabilities, clarify the relevant visible section first and align the structured data.

## 4. Evidence for future milestones

- When a read-only prototype exists, publish a reproducible walkthrough with synthetic inputs, supported systems and explicit limitations.
- Before enabling data capture or cloud models, review data flows, deletion, retention and permission controls. Update the privacy policy and its date.
- When measurements exist, publish a separate methodology and results page with hardware, model, sample sizes and reproduction steps.
- Add stable URLs to the sitemap, cross-link from the project article, and update the machine-readable [project summary](../site/llms.txt). That optional file is a convenience for readers and tools. Search visibility must rely on crawlable pages and reliable evidence.

## References

- [Google guidance for generative AI in Search](https://developers.google.com/search/docs/fundamentals/ai-optimization-guide)
- [OpenAI crawler roles](https://openai.com/bot/)
- [GitHub Pages data collection](https://docs.github.com/en/pages/getting-started-with-github-pages/what-is-github-pages#data-collection)
