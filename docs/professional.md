# WEBwarden Professional

**Planned edition for businesses and public services.** An organization could assign licenses from a shared pool and commission extensions for its own workflows. Pricing, pack sizes, seat definitions, support terms and availability are still open.

## A rollout an administrator can test

Consider a municipality that wants to keep confidential documents inside its own services. An administrator could try a new transfer rule on sample files, see which destinations would be affected and deploy it to a pilot group. Staff could still submit documents to the approved portal. A transfer to an unapproved AI service would stop locally, with an explanation and a safe way back.

The proposed administration report would show the policy revision, decision and reason. A reviewer could check deployment coverage without collecting the document, prompt or browsing history.

| Planned capability | How we will check it |
| --- | --- |
| [Managed protection](https://github.com/duggytuxy/webwarden/issues/29) | Separate author and approver roles. Preview conflicts, stage a signed policy by group and recover from a bad update without losing mandatory protections. |
| [Local transfer controls](https://github.com/duggytuxy/webwarden/issues/20) | Exercise approved intranet services and blocked destinations, including [generative AI](https://github.com/duggytuxy/webwarden/issues/21). Verify the receiving endpoint, legitimate workflows and the boundaries of managed profiles. |
| [Custom enterprise extensions](https://github.com/duggytuxy/webwarden/issues/30) | Develop an integration against a documented API. Test on synthetic data, distribute signed builds privately and revoke access without granting extensions control over browser security. |

## Volume licensing

The browser core remains available under the [MIT License](../LICENSE). The planned volume licenses cover optional Professional capabilities and services. Building and running the MIT browser must remain independent of enrollment.

[License management](https://github.com/duggytuxy/webwarden/issues/28) will run outside this GitHub repository through a dedicated relay. The repository tracks the public design and tests. The service implementation, customer records, activation material, private keys and organization-specific extensions stay outside it.

- Check signed entitlements locally. Keep renewal outside the page loading path. Limit exchanges to the identifiers and rights needed to manage assigned seats.
- Keep URLs, page content, prompts, extension inventories and browsing activity out of license traffic. Separate license administration from policy approval, software updates and extension signing.
- Define and test an offline validity limit, renewal, reassignment, revocation and administrator recovery. Loss of the relay must preserve baseline protections and mandatory restrictions.

## Keeping the browser lightweight

Load optional components only when enabled. An unenrolled installation should start no licensing service and send no license requests. Compare startup time, memory, idle CPU, request latency and frame times on the [desktop test matrix](https://github.com/duggytuxy/webwarden/issues/27). Publish measured results and limitations before claiming support.

[Project overview](../README.md) · [Roadmap](https://github.com/duggytuxy/webwarden/milestones) · [Security policy](../SECURITY.md)
