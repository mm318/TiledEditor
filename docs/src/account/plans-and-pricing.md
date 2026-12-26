---
title: Plans & Pricing
description: Compare CodeCraft's Free, Pro, and Business plans, and understand token-based usage metering, spend limits, and trial details.
---

# Plans & Pricing

For costs and more information on pricing, visit [CodeCraft's pricing page](https://zed.dev/pricing).

CodeCraft works without AI features or a subscription. No [authentication](../authentication.md) is required for the editor itself.

## Plans {#plans}

|                                                          | Free | Pro       | Student       | Business  |
| -------------------------------------------------------- | ---- | --------- | ------------- | --------- |
| CodeCraft-hosted AI models                                     | —    | ✓         | GPT Luna only | ✓         |
| [AI via own API keys](../ai/use-api-access.md)           | ✓    | ✓         | ✓             | ✓         |
| [External Agents](../ai/external-agents.md)              | ✓    | ✓         | ✓             | ✓         |
| Edit Predictions                                         | —    | Unlimited | Unlimited     | Unlimited |
| [Org-wide admin controls](../business/admin-controls.md) | —    | —         | —             | ✓         |
| Roles & permissions                                      | —    | —         | —             | ✓         |
| Consolidated billing                                     | —    | —         | —             | ✓         |

### CodeCraft Free {#free}

CodeCraft is free to use. You can configure AI agents with your own API keys via [Use API Access](../ai/use-api-access.md). CodeCraft's hosted models and [Edit Predictions](../ai/edit-prediction.md) require a Pro, Student, or Business plan. You can still use edit predictions from [other providers](../ai/edit-prediction.md#other-providers), like GitHub Copilot or a local model.

### CodeCraft Pro {#pro}

CodeCraft Pro includes access to all hosted AI models and Edit Predictions. The plan includes $5 of monthly token credit; usage beyond that is billed at the rates listed on [CodeCraft-Hosted Models](./codecraft-hosted-models.md). A [trial of CodeCraft Pro](#trials) includes $5 of GPT-6 Luna usage and unlimited Edit Predictions for 14 days from when you start the trial.

For details on billing and payment, see [Individual Billing](./billing.md).

### CodeCraft Business {#business}

CodeCraft Business gives members with a paid Business seat access to all of CodeCraft's hosted AI models, unlimited Edit Predictions, plus org-wide controls for administrators: which AI features are available, what data leaves your organization, and how AI spend is tracked. Paid seats and AI usage are consolidated into a single invoice.

For a full feature overview, see [CodeCraft Business](../business/overview.md). For billing details, see [Billing](./billing.md#organization).

### Student Plan {#student}

The [CodeCraft Student plan](https://zed.dev/education) includes unlimited [Edit Predictions](../ai/edit-prediction.md) and $10/month in [hosted AI credits](./codecraft-hosted-models.md) for GPT Luna only. The plan is free for one year for verified university students. New applications are currently paused.

You can still use your [own API keys](../ai/use-api-access.md) or [External Agents](../ai/external-agents.md) to access other models. These do not use your Student-plan credits.

## Usage {#usage}

Usage of CodeCraft's hosted models is measured on a token basis, converted to dollars at the rates listed on [CodeCraft-Hosted Models](./codecraft-hosted-models.md) (list price from the provider, +10%).

Monthly included credit resets on your monthly billing date. To view your current usage, navigate to the Billing page at [dashboard.zed.dev](https://dashboard.zed.dev). Usage data from our metering provider, Orb, is embedded on that page.

## Spend Limits {#usage-spend-limits}

### CodeCraft Pro {#pro-spend-limits}

On your Billing page you'll find an input for `Monthly Spend Limit`. For CodeCraft Pro, the dollar amount here specifies your pre-tax _monthly_ limit for spend on tokens, _not counting_ the $5/month included with your Pro subscription.

The default value for Pro users is $10, for a total monthly spend with CodeCraft of $20 ($10 for your Pro subscription, $10 in incremental token spend). This can be set to $0 to limit your spend with CodeCraft to exactly $10/month. If you adjust this limit _higher_ than $10 and consume more than $10 of incremental token spend, that usage may be billed during the month via [CodeCraft Pro threshold billing](./billing.md#threshold-billing).

Once the spend limit is hit, we'll stop any further usage until your token spend limit resets.

### CodeCraft Business {#business-spend-limits}

On CodeCraft Business, administrators set a pre-tax org-wide spend limit from the Data & Privacy page in the organization dashboard. Seats and AI usage are consolidated into [Organization billing](./billing.md#organization). Once the org-wide spend limit is reached, we'll stop hosted model usage for members until the limit resets or an administrator raises it.

> **Note:** Spend limits are a CodeCraft Pro and Business feature. Student plan users cannot configure spend limits; usage is capped at the $10/month included credit.

### Trials {#trials}

Trials include $5 of GPT-6 Luna usage and unlimited Edit Predictions for 14 days from when you start the trial. GPT-6 Luna is the only hosted model available during the trial. CodeCraft and Delta share the same $5 trial balance. No credit card is required.

Trials automatically convert to CodeCraft Free when they end. No cancellation is needed to prevent conversion to CodeCraft Pro.
