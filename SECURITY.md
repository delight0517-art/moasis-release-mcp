# Security policy

This project stores local release checkpoints and approval summaries. Do not include secrets or personal data in those records.

Please report suspected vulnerabilities privately to the repository owner rather than posting exploit details publicly. Do not include credentials, access tokens, cookies, payment information, or private tester data in issue reports.

Future write-capable adapters must bind one-time approvals to a precise tool, target and action digest, reject unknown/replayed IDs, and verify provider readback before returning success. The current core records approval state but does not execute external actions.
