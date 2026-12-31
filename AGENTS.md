# pam_faced

## Iteration speed

Iterate as fast as the goal allows, and reach the goal in full. The loop from an edit to a seen result takes seconds. A slower test, build or script is a defect: find the cause and fix it before you go on.

- Think from first principles: ask how fast the hardware and the problem allow this to be, measure how far you are from that limit, and remove what wastes the time.
- Write data work and anything that runs again in C++ or Blood. Use Python for ML code and ready libraries, and the shell for a few commands. Keep the language of existing code unless it is slow and in your way.
- Before a run over much data, optimize on a small sample: a better algorithm first, then flat arrays, SIMD and all useful threads. Check the result, estimate the whole time, and only then start the full run.
- Test everything the change can break, and nothing else. Then push and merge at once, in small finished parts.
- Run no end-to-end tests or whole suites unless the change cannot be checked in a smaller way. Add no CI/CD.
- A short downtime in production is acceptable when it gets the result sooner. Know the way back and lose no data.
