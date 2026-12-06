# Change 0079 — Project execution ABI candidate

Refs #125, #142 and validation candidate #170. Branch-only implementation for the requested Remote multi-file feature. No production ABI adoption or consumer repin until reviewed and qualified. Retain the single public ProjectSource owner in the host candidate.

Use negotiated ABI 2 plus the two project input exports, with identical callback signature and bounds. No new imports, filesystem access, permission, native fallback or source quotas. Same Runtime report/event/handler lifecycle for single and project input, fresh store, mutually exclusive input and configured transport. Public project call on ABI 1/2 fails before dispatch. Project hash/size/module metadata only. Source-only APIs and ABI 1/2 remain unchanged.

Qualify actual guest/host single and project execution, unchanged transport, missing module, helper replacement, old ABI rejection, wrong identities, missing config, one-use input and recovery. Synthetic callback/diagnostic qualification is not actual native CAD. Source snapshot resolution and Remote integration are separate. No release.
