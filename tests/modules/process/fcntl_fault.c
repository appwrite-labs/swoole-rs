#define _GNU_SOURCE
#include <dlfcn.h>
#include <errno.h>
#include <fcntl.h>
#include <poll.h>
#include <signal.h>
#include <stdarg.h>
#include <stdlib.h>
#include <string.h>
#include <sys/socket.h>

#ifndef __has_feature
#define __has_feature(x) 0
#endif

#if __has_feature(address_sanitizer) || defined(__SANITIZE_ADDRESS__)
/* failures.py prepends this fixture for PHP. Drop just that entry before PHP
 * starts so the sanitizer's symbolizer inherits the original preloads. Forked
 * workers still inherit the mapping and its fault injection. */
__attribute__((constructor)) static void restore_preload(void) {
    const char *preload = getenv("LD_PRELOAD");
    if (preload && getenv("SWR_TEST_FAULT_EXTENSION")) {
        const char *original = strchr(preload, ':');
        if (original) {
            setenv("LD_PRELOAD", original + 1, 1);
        } else {
            unsetenv("LD_PRELOAD");
        }
    }
}
#endif

/* Keep this fixture's fcntl visible when PHP loads the engine with RTLD_DEEPBIND.
 * The engine must still load after its PHP extension dependencies. */
void *dlopen(const char *name, int flags) {
    void *(*next)(const char *, int) = dlsym(RTLD_NEXT, "dlopen");
    const char *engine = getenv("SWR_TEST_FAULT_EXTENSION");
    if (name && engine && strcmp(name, engine) == 0) {
        flags &= ~RTLD_DEEPBIND;
    }
    return next(name, flags);
}

/* Fail only the descriptor setup of a socket that has already started listening. */
int fcntl(int fd, int command, ...) {
    int (*next)(int, int, ...) = dlsym(RTLD_NEXT, "fcntl");
    int listening = 0;
    socklen_t size = sizeof(listening);
    if (command == F_GETFL && getenv("SWR_TEST_FAIL_FCNTL") &&
        getsockopt(fd, SOL_SOCKET, SO_ACCEPTCONN, &listening, &size) == 0 && listening) {
        errno = EIO;
        return -1;
    }
    if (command == F_GETFD || command == F_GETFL || command == F_GETOWN ||
        command == F_GETSIG || command == F_GETLEASE || command == F_GETPIPE_SZ || command == F_GET_SEALS) {
        return next(fd, command);
    }
    va_list args;
    va_start(args, command);
    switch (command) {
    case F_DUPFD: case F_DUPFD_CLOEXEC: case F_SETFD: case F_SETFL:
    case F_SETOWN: case F_SETSIG: case F_SETLEASE: case F_NOTIFY:
    case F_SETPIPE_SZ: case F_ADD_SEALS: {
        int value = va_arg(args, int);
        va_end(args);
        return next(fd, command, value);
    }
    default: {
        void *value = va_arg(args, void *);
        va_end(args);
        return next(fd, command, value);
    }
    }
}

/* Deliver a stop after the worker has committed to waiting, before the kernel sleeps. */
int poll(struct pollfd *fds, nfds_t count, int timeout) {
    int (*next)(struct pollfd *, nfds_t, int) = dlsym(RTLD_NEXT, "poll");
    if (timeout < 0 && getenv("SWR_TEST_STOP_BEFORE_POLL")) {
        unsetenv("SWR_TEST_STOP_BEFORE_POLL");
        raise(SIGTERM);
    }
    return next(fds, count, timeout);
}
