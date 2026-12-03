# Test-only certificate authority

Used by `daylight-c2pa`'s tests to sign JPEGs with the C2PA SDK and prove
the Trusted / Valid / generated / composite paths. **Not trusted anywhere
outside these tests.** The CA's private key was deleted after issuing the
signer certificate, so nothing else can be issued under it. `leaf.pkcs8.key`
is the signer's key, committed deliberately for tests.

**Throwaway test CA: this is not a leaked secret.** The key here signs
nothing outside this crate's tests, no production system or trust list
includes the CA, and secret scanners flagging `leaf.pkcs8.key` can ignore
it. Never reuse this CA or key for anything real.
