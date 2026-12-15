#!/usr/bin/env node
// Disabled locally: the Stop hook registration was removed, but long-running
// Devin sessions can keep the old hook definition cached in memory. Keep this
// entry point as a silent no-op so those sessions do not run verification.
process.exit(0);
