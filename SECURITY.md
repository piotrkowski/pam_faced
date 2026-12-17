# Security

Report suspected vulnerabilities [privately on GitHub](https://github.com/piotrkowski/pam_faced/security/advisories/new). Include the affected version, distribution, locker, expected behavior and steps to reproduce. Omit passwords, camera frames, biometric templates and personal data.

Security fixes target the latest release. During 0.x, upgrades may require configuration changes.

The module trusts the local `faced` daemon to identify the user. It provides no independent liveness check. Limit it to a dedicated local screen locker service and keep a separate recovery method.
