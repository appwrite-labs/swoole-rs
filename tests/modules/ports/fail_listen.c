#define _GNU_SOURCE
#include <dlfcn.h>
#include <errno.h>
#include <sys/socket.h>
#include <unistd.h>

/* Give an incorrectly early manager time to enter its PHP bootstrap. */
int listen(int fd, int backlog) {
    (void) fd;
    (void) backlog;
    usleep(300000);
    errno = EADDRINUSE;
    return -1;
}

/* PHP uses DEEPBIND for extensions; let this fixture intercept their libc calls. */
void *dlopen(const char *path, int flags) {
    void *(*real_dlopen)(const char *, int) = dlsym(RTLD_NEXT, "dlopen");
    return real_dlopen(path, flags & ~RTLD_DEEPBIND);
}
