# Managed profiles in WEBwarden

**Planned capabilities.** A school, company or municipality could manage work profiles and develop extensions for its internal tools. The same [MIT-licensed browser](../LICENSE) will work without registration on a personal device.

## A rollout an administrator can test

Consider a municipality that wants to keep confidential documents inside its own services. An administrator could try a new transfer rule on sample files, see which destinations would be affected and deploy it to a pilot group. Staff could still submit documents to the approved portal. A transfer to an unapproved AI service would stop locally, with an explanation and a safe way back.

The proposed administration report would show the policy revision, decision and reason. A reviewer could check deployment coverage without collecting the document, prompt or browsing history.

| Planned capability | How we will check it |
| --- | --- |
| [Managed protection](https://github.com/duggytuxy/webwarden/issues/29) | Separate author and approver roles. Preview conflicts, stage a signed policy by group and recover from a bad update without losing mandatory protections. |
| [Local transfer controls](https://github.com/duggytuxy/webwarden/issues/20) | Exercise approved intranet services and blocked destinations, including [generative AI](https://github.com/duggytuxy/webwarden/issues/21). Verify the receiving endpoint, legitimate workflows and the boundaries of managed profiles. |
| [Signed internal extensions](https://github.com/duggytuxy/webwarden/issues/30) | Develop an integration against a documented API. Test on synthetic data, distribute signed builds privately and revoke access without granting extensions control over browser security. |

## Optional enrollment

[Profile enrollment](https://github.com/duggytuxy/webwarden/issues/28) links a work profile to an organization. On a shared computer, [each user’s accounts and sessions](https://github.com/duggytuxy/webwarden/issues/18) must stay separate. Enrolling one profile must leave personal profiles untouched.

- Verify signed enrollment records locally. Bind each record to the organization, deployment and profile. Check expiry, reject replay and test renewal, reassignment, revocation and administrator recovery.
- Keep enrollment separate from policy approval, extension signing and browser updates. Exchange only the identifiers and proofs needed for access. Exclude URLs, page contents, prompts, extension inventories and browsing activity. Keep private keys, operational records and internal extensions out of this repository.
- Keep renewal outside the page loading path. Define the maximum offline interval and test outages. Maintain baseline protection and mandatory restrictions until an authorized administrator removes management.

## Keeping the browser lightweight

Load optional components only when enabled. An unmanaged installation must start no management service and send no management requests. Compare startup time, memory, idle CPU, request latency and frame times on the [desktop test matrix](https://github.com/duggytuxy/webwarden/issues/27). Publish measured results and limitations before claiming support.

[Project overview](../README.md) · [Roadmap](https://github.com/duggytuxy/webwarden/milestones) · [Security policy](../SECURITY.md)
