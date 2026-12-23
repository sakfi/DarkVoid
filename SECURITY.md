# Security Policy

## Supported Versions

| Version | Supported |
| ------- | --------- |
| `v1.x`  | Yes       |
| `< 1.0` | No        |

## Reporting a Vulnerability

Please report security vulnerabilities privately using **GitHub Security Advisories**:
`https://github.com/sakfi/DarkVoid/security/advisories/new`

Do **not** open a public issue for security vulnerabilities. Include a clear description, reproduction steps, affected version, and potential impact.

## Runtime Binary & SHA-256 Verification Policy

- DarkVoid never bundles proprietary third-party SDK DLLs in source control or GitHub Releases.
- All runtime SDK verification and local fallback staging performed by `scripts/get-runtimes.ps1` and the `System` tab enforces strict **SHA-256 digest matching** against pinned hashes before installing or loading any DLL.
- The Windows launcher applies proxy-DLL hardening (`/DEPENDENTLOADFLAG:0x800` and `SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32)`).
- Never disable SHA-256 checks or replace DLLs with unverified binaries from unknown sources.
