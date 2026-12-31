// Static musl has no dynamic linker, so Blood's runtime dlsym probe for
// __libc_single_threaded always misses and falls back to reading
// /proc/self/environ on first allocation (~10 extra syscalls). rls is a static
// executable with no foreign threads and never calls setenv, so publish the
// single-threaded fact the runtime looks for. Other probes stay unresolved,
// matching the static musl default.
static char rls_single_threaded = 1;

void *dlsym(void *handle, const char *name) {
    (void)handle;
    if (!name) return 0;
    const char *want = "__libc_single_threaded";
    while (*name && *want && *name == *want) {
        name++;
        want++;
    }
    if (*name == 0 && *want == 0) return &rls_single_threaded;
    return 0;
}
