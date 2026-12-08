# KarsaOS — Content Management, Business Academy & Marketing Automation

## 1. Editorial Lifecycle & Role Separation
States: `DRAFT` → `IN_REVIEW` → `REVISION_REQUIRED` → `APPROVED` → `SCHEDULED` → `PUBLISHED` → `UNPUBLISHED` → `ARCHIVED`.
- **Writers** (`writer`, `learning_creator`): create/edit drafts and submit for review; **cannot publish** (`403 Forbidden`).
- **Editors** (`editor`, `marketing_admin`): review, request revision, or approve content; restore prior `content_revisions`.
- **Publishers** (`publisher`, `marketing_admin`): publish/unpublish approved items; publishing updates public `/blog/:slug` and `/sitemap.xml` immediately without redeploying the Worker.
- **Public Isolation**: Public endpoints strictly filter `WHERE status = 'PUBLISHED'`; drafts and unpublished items return `404`.

## 2. Business Academy (`academy_*`)
- Editors manage courses, modules, public indexable lessons, restricted member-only lessons, and quizzes directly via `/api/v1/learning/*`.
- Public lessons render as semantic crawlable HTML at `/learn/:course_slug/:lesson_slug` with `Course` JSON-LD (no false accreditation claims).
- Restricted lessons enforce authentication before returning content. Quiz scoring runs deterministically in Rust and persists progress in `academy_progress`.

## 3. Marketing Automation Builder (`TRIGGER → CONDITION → ACTION → APPROVAL → RESULT`)
- **Human Approval Gate (Non-Bypassable Default)**: Any workflow generating or drafting AI articles, business news, or academy lessons halts in `AWAITING_APPROVAL` until an authorized Editor approves; direct AI auto-publish without explicit low-risk policy is blocked.
- **SSRF & Secret Protection**: Outbound webhook nodes reject loopback (`127.0.0.0/8`, `::1`), RFC1918 private networks (`10.0.0.0/8`, `172.16.0.0/12`, `192.168.0.0/16`), and cloud metadata IPs (`169.254.169.254`). Credentials/secrets are never returned in workflow definitions.
- **Idempotency & Quotas**: Every workflow execution uses deterministic `(workflow_id, idempotency_key)` deduplication so retries never create duplicate articles or social posts, and respects daily step/execution caps while deferring to critical POS transaction traffic under capacity limits.
